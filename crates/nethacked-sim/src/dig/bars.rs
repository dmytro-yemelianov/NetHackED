//! Iron bars: what flies at them, what strikes them and what dissolves them.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{ItemKindId as K, Material, MonsterSize, Skill};
use nethacked_i18n::{BarSound, Messages};
use nethacked_types::{Coord, DoorState, ItemClass, Tile};

use crate::actions::equipment::resolve_item_def;
use crate::events::GameEvent;
use crate::wish::WT_IRON_BALL_INCR;
use crate::world::{say, SimulationWorld};

/// C's `breakflags` of [`SimulationWorld::hit_bars`].
#[derive(Clone, Copy, Default)]
struct BreakFlags {
    /// `BRK_BY_HERO`
    by_hero: bool,
    /// `BRK_FROM_INV`
    from_inv: bool,
    /// `BRK_MELEE`
    melee: bool,
    /// `BRK_KNOWN2BREAK` and `BRK_KNOWN2NOTBREAK`
    known: Option<bool>,
}

impl SimulationWorld {
    /// C `dissolve_bars(x, y)`: the bars at `at` are gone.
    // not modelled: Is_special, a special level's bars leave a floor outside
    // a room too (M6b)
    // C: monmove.c dissolve_bars
    pub(crate) fn dissolve_bars(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let tile = if self.level.sq(at).edge {
            Tile::Door {
                state: DoorState::NoDoor,
                trapped: false,
            }
        } else if self.in_rooms(at, 0).is_empty() {
            Tile::Corr
        } else {
            Tile::Room
        };
        self.level.set_tile(at, tile);
        if at == self.hero_coord() {
            self.switch_terrain(events);
        }
    }

    /// C `domove_fight_ironbars(x, y)`: the hero strikes the bars at `at` with
    /// what she wields. Whether there are bars and a weapon.
    // C: hack.c domove_fight_ironbars
    pub(crate) fn domove_fight_ironbars(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let bars = *self.level.get_tile(at) == Tile::IronBars;
        let Some(mut obj) = self.uwep().filter(|_| bars) else {
            return false;
        };
        let breaks = self.breaktest(obj);
        if breaks {
            if self.arena.items[obj].quantity > 1 {
                obj = self.splitobj(obj, 1);
            } else {
                self.setuwep(None, events);
            }
            self.freeinv(obj);
        }
        let flags = BreakFlags {
            by_hero: true,
            from_inv: true,
            melee: true,
            known: Some(breaks),
        };
        let here = self.hero_coord();
        self.hit_bars(&mut Some(obj), here, at, flags, events);
        true
    }

    /// C `hits_bars(obj_p, x, y, barsx, barsy, always_hit, whodidit)`: whether
    /// `obj` does not pass through the bars. `whodidit` is 1 for the hero, 0
    /// for another and -1 for a question alone; `obj` is `None` if it broke.
    // C: mthrowu.c hits_bars
    pub(crate) fn hits_bars(
        &mut self,
        obj: &mut Option<ItemId>,
        at: Coord,
        bars: Coord,
        always_hit: i32,
        whodidit: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(otmp) = *obj else {
            return false;
        };
        let hits = always_hit != 0 || self.too_big_for_bars(otmp);
        if hits && whodidit != -1 {
            let flags = BreakFlags {
                by_hero: whodidit == 1,
                ..BreakFlags::default()
            };
            self.hit_bars(obj, at, bars, flags, events);
        }
        hits
    }

    /// `hits_bars`: what does not fit between the bars.
    // C: mthrowu.c hits_bars
    fn too_big_for_bars(&self, obj: ItemId) -> bool {
        let otyp = self.otyp(obj);
        let more_than_tiny = || {
            let species = self.corpsenm(obj).map(|m| self.ruleset.monsters[m].size);
            species.is_some_and(|size| size > MonsterSize::Tiny)
        };
        match self.arena.items[obj].class {
            ItemClass::Weapon => {
                let skill = self.weapon_obj(obj).and_then(|o| o.skill);
                let missile = [Skill::Bow, Skill::Crossbow, Skill::Dart, Skill::Shuriken];
                // but not dagger
                !matches!(skill, Some((Skill::Spear | Skill::Knife, false)))
                    && !skill.is_some_and(|(s, launched)| launched && missile.contains(&s))
            }
            ItemClass::Armor => {
                let def = resolve_item_def(&self.arena.items[obj], &self.ruleset);
                let slot = def.and_then(|d| d.armor.as_ref()).map(|a| a.slot);
                slot != Some(ArmorSlot::Gloves)
            }
            ItemClass::Tool => !matches!(
                otyp,
                Some(
                    K::SKELETON_KEY
                        | K::LOCK_PICK
                        | K::CREDIT_CARD
                        | K::TALLOW_CANDLE
                        | K::WAX_CANDLE
                        | K::LENSES
                        | K::TIN_WHISTLE
                        | K::MAGIC_WHISTLE
                )
            ),
            ItemClass::Rock => otyp != Some(K::STATUE) || more_than_tiny(),
            ItemClass::Food => {
                matches!(otyp, Some(K::MEAT_STICK | K::ENORMOUS_MEATBALL))
                    || (otyp == Some(K::CORPSE) && more_than_tiny())
            }
            ItemClass::Spellbook | ItemClass::Wand | ItemClass::Ball | ItemClass::Chain => true,
            _ => false,
        }
    }

    /// C `hit_bars(objp, objx, objy, barsx, barsy, breakflags)`: `obj`, which
    /// is at `at`, strikes the bars. `obj` is `None` if it broke.
    // C: mthrowu.c hit_bars
    fn hit_bars(
        &mut self,
        obj: &mut Option<ItemId>,
        at: Coord,
        bars: Coord,
        flags: BreakFlags,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(otmp) = *obj else {
            return;
        };
        let acid = self.otyp(otmp) == Some(K::POT_ACID);
        let breaks = flags.known.unwrap_or_else(|| self.breaktest(otmp));
        if breaks && self.breaks_known(otmp, at, (flags.by_hero, flags.from_inv), events) {
            *obj = None; // object is now gone
            if acid {
                self.acid_on_bars(bars, events); // breakage makes its own noises
            }
            return;
        }
        let soft = self.harmless_missile(otmp) || self.is_flimsy(otmp);
        if !self.deaf() {
            let sound = self.bar_sound(otmp);
            say(events, Messages::bars_ring(sound, self.locale));
        }
        let mut noise = if soft { 0 } else { 4 * 4 };
        let otyp = self.otyp(otmp);
        if flags.by_hero && matches!(otyp, Some(K::WAR_HAMMER | K::HEAVY_IRON_BALL)) {
            // iron ball isn't a weapon or wep-tool so doesn't use obj->spe
            let spe = if otyp == Some(K::HEAVY_IRON_BALL) {
                (self.weight(otmp) / WT_IRON_BALL_INCR) as i32 // 3+ for iron ball
            } else {
                self.arena.items[otmp].enchantment.into()
            };
            // chance: used in saving throw for the bars; more likely to break
            // those when 'chance' is _lower_
            let chance = if flags.melee { 40 } else { 60 } - self.acurrstr() - spe;
            if self.rn2(chance.max(2) as u32) == 0 {
                say(events, Messages::you_break_the_bars(self.locale));
                self.dissolve_bars(bars, events);
                noise *= 2;
            }
        }
        if noise != 0 {
            self.wake_nearto(bars, noise, events);
        }
    }

    /// `hit_bars`: a potion of acid broke on the bars at `bars`.
    // C: mthrowu.c hit_bars
    fn acid_on_bars(&mut self, bars: Coord, events: &mut Vec<GameEvent>) {
        let nodissolve = self.level.sq(bars).nondiggable;
        if self.cansee(bars) && !nodissolve {
            say(events, Messages::iron_bars_dissolved(self.locale));
        } else if let Some(hears) = self.you_hear() {
            let line = Messages::hears_hissing(hears, self.hallucination(), self.locale);
            say(events, &line);
        }
        if !nodissolve {
            self.dissolve_bars(bars, events);
        }
    }

    /// `hit_bars`: C's `barsounds`.
    // C: mthrowu.c hit_bars
    fn bar_sound(&self, obj: ItemId) -> BarSound {
        let coin = self.arena.items[obj].class == ItemClass::Coin;
        if matches!(self.otyp(obj), Some(K::BOULDER | K::HEAVY_IRON_BALL)) {
            BarSound::Whang
        } else if self.harmless_missile(obj) {
            BarSound::Whap
        } else if self.is_flimsy(obj) {
            BarSound::Flapp
        } else if coin || matches!(self.material(obj), Material::Gold | Material::Silver) {
            BarSound::Clink
        } else {
            BarSound::Clonk
        }
    }
}

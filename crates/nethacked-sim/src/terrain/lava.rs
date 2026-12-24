//! The hero in lava (C trap.c `lava_effects`, `sink_into_lava`), card W1.

use nethacked_arena::ItemId;
use nethacked_data::mondata::likes_lava;
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId as M, Prop};
use nethacked_i18n::{LiquidLine, Messages};
use nethacked_types::{DamageType, ItemClass};

use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::monmove::lined::M_SEEN_FIRE;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

/// C `lava_killer` (trap.c:89).
const LAVA_KILLER: &str = "molten lava";

/// The items lava burned, as `lava_effects` counts them.
#[derive(Default)]
struct Burnt {
    count: u32,
    told: u32,
}

impl SimulationWorld {
    /// C `lava_effects()`: the hero is in the lava of her square. True when
    /// she was saved from it and is elsewhere, and when she died.
    // not modelled: feel_newsym, the lava a blind hero feels (M7)
    // C: trap.c lava_effects
    pub(crate) fn lava_effects(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let dmg = self.d(6, 6) as i32; // only applicable for water walking
        self.burn_away_slime(events);
        if self.youmonst_data().is_some_and(likes_lava) {
            return false;
        }
        let resists = self.fire_resistance();
        let survives = resists || (self.wwalking() && dmg < self.hero_hp());
        // flagged before any message
        let protected = if survives {
            None
        } else {
            self.lava_dooms_pack()
        };
        let mut burnt = Burnt::default();
        self.lava_burns_boots(protected, &mut burnt, events);
        if !resists {
            if self.wwalking() {
                self.liquid_line(LiquidLine::LavaBurnsYou, events);
                if survives {
                    if self.losehp(dmg, Killer::by(LAVA_KILLER), events) {
                        return true;
                    }
                    return self.burn_stuff(dmg, events);
                }
            } else {
                let what = self.waterbody_name(self.hero_coord());
                let line = Messages::you_fall_into(false, what, false, self.locale);
                say(events, &line);
            }
            self.lava_burns_pack(protected, burnt, events);
            return self.burns_in_lava(dmg, events);
        }
        let stuck = self.plight.utrap != 0 && self.plight.utraptype == UTrapType::Lava;
        if !self.wwalking() && !stuck && self.sinks_into_lava(events) {
            return true;
        }
        self.burn_stuff(dmg, events)
    }

    /// `lava_effects`: what is to burn is `in_use`. The one item that is so
    /// already, which `remove_worn_item` takes off, its caller keeps.
    // C: part of trap.c lava_effects
    fn lava_dooms_pack(&mut self) -> Option<ItemId> {
        let mut protected = None;
        for obj in self.invent() {
            if self.arena.items[obj].obj.in_use {
                if protected.is_none() {
                    protected = Some(obj);
                    self.arena.items[obj].obj.in_use = false;
                }
            } else if self.lava_burns(obj) {
                self.arena.items[obj].obj.in_use = true;
            }
        }
        protected
    }

    /// The hit points of the hero's own form, C `u.uhp`.
    fn hero_hp(&self) -> i32 {
        let hero = self.arena.actors.get(self.player_id);
        hero.map_or(0, |h| h.hp as i32)
    }

    /// Whether lava destroys `obj` in the pack of a hero it kills.
    // C: trap.c lava_effects
    fn lava_burns(&mut self, obj: ItemId) -> bool {
        let item = &self.arena.items[obj];
        let potion = item.class == ItemClass::Potion;
        let proofed = item.proofed;
        (self.is_organic(obj) || potion)
            && !proofed
            && self.oc_oprop(obj) != Some(Prop::FireRes)
            && !matches!(self.otyp(obj), Some(K::SCR_FIRE | K::SPE_FIREBALL))
            && !self.obj_resists(obj, 0, 0) // for invocation items
    }

    /// C `is_organic(otmp)` (objclass.h).
    pub(crate) fn is_organic(&self, obj: ItemId) -> bool {
        self.material_of(obj).is_some_and(|m| m <= Material::Wood)
    }

    /// `lava_effects`: the boots are the first to come into contact with it,
    /// and with them goes the water walking.
    // C: trap.c lava_effects
    fn lava_burns_boots(
        &mut self,
        protected: Option<ItemId>,
        burnt: &mut Burnt,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(boots) = self.worn.uarmf else {
            return;
        };
        let organic = self.is_organic(boots) && !self.arena.items[boots].proofed;
        if self.arena.items[boots].obj.in_use || organic {
            self.bursts(boots, burnt, events);
            self.boots_off_in(true, events);
            if Some(boots) != protected {
                self.useup(boots);
            }
            burnt.count += 1;
        }
    }

    /// "Your cloak bursts into flame!"
    fn bursts(&mut self, obj: ItemId, burnt: &mut Burnt, events: &mut Vec<GameEvent>) {
        let verb = Messages::verb_burst(self.is_plural(obj), self.locale);
        let bursts = self.yobjnam2_observe(obj, Some(verb));
        say(events, &Messages::bursts_into_flame(&bursts, self.locale));
        burnt.told += 1;
    }

    /// `lava_effects`: the doomed things of the pack burn; only a hero who
    /// will live is told.
    // C: trap.c lava_effects
    fn lava_burns_pack(
        &mut self,
        protected: Option<ItemId>,
        mut burnt: Burnt,
        events: &mut Vec<GameEvent>,
    ) {
        let told = self.lifesaved();
        for obj in self.invent() {
            if Some(obj) == protected {
                // skipped; the caller expects to retain access
                self.arena.items[obj].obj.in_use = true;
            } else if self.otyp(obj) == Some(K::SPE_BOOK_OF_THE_DEAD) {
                if told && !self.blind() {
                    let name = self.xname_observe(obj);
                    say(events, &Messages::glows_dark_red(&name, self.locale));
                }
            } else if self.arena.items[obj].obj.in_use {
                if self.worn.owornmask(obj).bits() != 0 {
                    if told {
                        self.bursts(obj, &mut burnt, events);
                    }
                    self.remove_worn_item(obj, true, events);
                }
                self.useupall(obj);
                burnt.count += 1;
            }
        }
        if told && burnt.count > burnt.told {
            let l = self.locale;
            let line = Messages::items_have_been_destroyed(burnt.count, burnt.told, l);
            say(events, &line);
        }
    }

    /// `lava_effects`: she burns to death; saved, she lands somewhere safe,
    /// or burns again.
    // C: trap.c lava_effects
    fn burns_in_lava(&mut self, dmg: i32, events: &mut Vec<GameEvent>) -> bool {
        let form = self.youmonst_data().and_then(|d| d.id);
        let boils = matches!(
            form,
            Some(M::WATER_ELEMENTAL | M::STEAM_VORTEX | M::FOG_CLOUD)
        );
        for _ in 0..2 {
            let line = match boils {
                true => LiquidLine::BoilAway,
                false => LiquidLine::BurnToCrisp,
            };
            self.liquid_line(line, events);
            events.extend(self.end_game(EndHow::Burning, Killer::by(LAVA_KILLER)));
            if self.ending.game.is_some() {
                return true;
            }
            // `spoteffects` waits until she is back on solid ground
            self.move_ctx.in_lava_effects = true;
            let saved = self.safe_teleds(true, events);
            self.move_ctx.in_lava_effects = false;
            if saved {
                self.rescued_from_terrain(EndHow::Burning, events);
                // suppress auto-pickup for this landing...
                self.spoteffects_here(false, events);
                return true;
            }
            self.liquid_line(LiquidLine::StillBurning, events);
        }
        // saved twice and still in the lava: a chance to try something else
        if !self.fire_resistance() {
            self.set_itimeout(Prop::FireRes, 5);
        }
        if !self.wwalking() {
            self.set_itimeout(Prop::Wwalking, 5);
        }
        self.burn_stuff(dmg, events)
    }

    /// `lava_effects` of a hero who resists fire: she sinks in. True when
    /// she died.
    // C: trap.c lava_effects
    fn sinks_into_lava(&mut self, events: &mut Vec<GameEvent>) -> bool {
        // C asks Fire_resistance again: only the boots burned in between
        let boil_away = !self.fire_resistance();
        let turns = self.rn2(4) + 4;
        let depth = if boil_away { 2 } else { self.rn2(4) + 12 };
        self.set_utrap(turns + (depth << 8), UTrapType::Lava);
        let what = self.waterbody_name(self.hero_coord());
        say(
            events,
            &Messages::sink_into_lava(what, !boil_away, self.locale),
        );
        match boil_away {
            true => self.monstunseesu(M_SEEN_FIRE),
            false => self.monstseesu(M_SEEN_FIRE),
        }
        let hp = self.hero_hp();
        let dmg = if boil_away { hp / 2 } else { 1 };
        hp > 1 && self.losehp(dmg, Killer::by(LAVA_KILLER), events)
    }

    /// C `burn_stuff:` of `lava_effects`.
    // C: trap.c lava_effects
    fn burn_stuff(&mut self, dmg: i32, events: &mut Vec<GameEvent>) -> bool {
        self.destroy_items(self.player_id, DamageType::Fire, dmg, events);
        let pack = self.invent();
        self.ignite_items(&pack, events);
        false
    }

    /// C `sink_into_lava()`: each turn the hero is stuck in lava; `umoved`
    /// is C's `u.umoved`: she tried to pull herself out this turn.
    // C: trap.c sink_into_lava
    pub(crate) fn sink_into_lava(&mut self, umoved: bool, events: &mut Vec<GameEvent>) {
        if self.plight.utrap == 0 || self.plight.utraptype != UTrapType::Lava {
            return;
        }
        if !self.level.get_tile(self.hero_coord()).is_lava() {
            self.reset_utrap(false, events); // this shouldn't happen either
            return;
        }
        if self.gods.uinvulnerable {
            return;
        }
        if !self.fire_resistance() {
            if let Some(hero) = self.arena.actors.get_mut(self.player_id) {
                hero.hp = hero.hp.div_ceil(3);
            }
        }
        self.plight.utrap = self.plight.utrap.saturating_sub(1 << 8);
        if self.plight.utrap < 1 << 8 {
            self.liquid_line(LiquidLine::SinkAndDie, events);
            self.burn_away_slime(events); // add insult to injury?
            events.extend(self.end_game(EndHow::Dissolved, Killer::by(LAVA_KILLER)));
            if self.ending.game.is_some() {
                return;
            }
            // can only get here via life-saving; try to get away from lava
            self.reset_utrap(true, events);
            // levitation or flight have become unblocked, otherwise Tport
            if !self.levitation() && !self.flying() {
                self.safe_teleds(true, events);
            }
        } else if !umoved {
            let slimed = self.uprop(Prop::Slimed).intrinsic;
            // can't fully turn into slime while in lava, but might not have
            // it be burned away until she has come awfully close
            if slimed != 0 && self.rnd(9) >= slimed & TIMEOUT {
                self.liquid_line(LiquidLine::SinkDeeper, events);
                self.burn_away_slime(events);
            } else {
                self.norep(events, LiquidLine::SinkDeeper.text(self.locale));
            }
            self.plight.utrap += self.rnd(4);
        }
    }
}

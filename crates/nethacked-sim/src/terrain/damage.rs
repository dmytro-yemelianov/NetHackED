//! Fire, lava and water on things (C trap.c `fire_damage` to
//! `water_damage_chain`, weapon.c `wet_a_towel`), card W1.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::attack_tables::DESTROY_STRINGS;
use nethacked_data::{ItemKindId as K, Material, Prop};
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{FloorLine, Messages};
use nethacked_types::{Buc, Coord, ItemClass};

use crate::elements::{ErodeResult, ErodeType, EF_DESTROY};
use crate::events::GameEvent;
use crate::identify::{is_box, is_container};
use crate::world::{say, SimulationWorld};

/// C `ER_NOTHING` (obj.h).
pub(crate) const ER_NOTHING: i32 = ErodeResult::Nothing as i32;
/// C `ER_GREASED`.
pub(crate) const ER_GREASED: i32 = ErodeResult::Greased as i32;
/// C `ER_DAMAGED`.
pub(crate) const ER_DAMAGED: i32 = ErodeResult::Damaged as i32;
/// C `ER_DESTROYED`.
pub(crate) const ER_DESTROYED: i32 = ErodeResult::Destroyed as i32;

/// C `ga.acid_ctx`: the potions of acid that exploded in this chain, by
/// whether the hero had seen them (`dknown`). It lives as long as the chain.
#[derive(Debug, Clone, Copy, Default)]
struct AcidCtx {
    dkn_boom: u32,
    unk_boom: u32,
    ctx_valid: bool,
}

/// C `Waterproof_container(o)` (obj.h:343).
fn waterproof_container(otyp: K) -> bool {
    matches!(otyp, K::OILSKIN_SACK | K::ICE_BOX) || is_box(otyp)
}

impl SimulationWorld {
    /// C `carried(obj)`.
    fn is_carried(&self, obj: ItemId) -> bool {
        self.arena.items[obj].location == ItemLocation::CarriedBy(self.player_id)
    }

    /// C `fire_damage(obj, force, x, y)`: `obj` burns, `force` without the
    /// luck that may save it. A burnt container spills on `at`. True when the
    /// object is gone.
    // C: trap.c fire_damage
    pub(crate) fn fire_damage(
        &mut self,
        obj: ItemId,
        force: bool,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // don't care if it's lit
        let in_sight = !self.blind() && self.couldsee(at);
        // not modelled: catch_lit, a lamp or candle the fire lights (M7)
        let otyp = self.otyp(obj);
        if otyp.is_some_and(is_container) || otyp == Some(K::STATUE) {
            return self.fire_burns_box(obj, force, at, in_sight, events);
        }
        // chance per item of sustaining damage: max luck 10%, average 75%,
        // awful (Luck < -4) 100%
        if !force && self.player_luck + 5 > self.rn2(20) as i32 {
            return false;
        }
        let dindx = match self.oclass(obj) {
            Some(ItemClass::Scroll | ItemClass::Spellbook)
                if matches!(otyp, Some(K::SCR_FIRE | K::SPE_FIREBALL)) =>
            {
                return false;
            }
            Some(ItemClass::Spellbook) if otyp == Some(K::SPE_BOOK_OF_THE_DEAD) => {
                if in_sight {
                    let book = self.the_xname_observe(obj);
                    say(events, &Messages::book_smokes(&book, false, self.locale));
                }
                return false;
            }
            Some(ItemClass::Scroll) => 3,
            Some(ItemClass::Spellbook) => 4,
            Some(ItemClass::Potion) if otyp != Some(K::POT_OIL) => 1,
            Some(ItemClass::Potion) => 2,
            _ => {
                let burnt = self.erode_obj(obj, None, ErodeType::Burn, EF_DESTROY, events);
                return burnt == ErodeResult::Destroyed;
            }
        };
        if in_sight {
            let name = self.yname2_observe(obj);
            let plural = self.arena.items[obj].quantity > 1;
            let how = DESTROY_STRINGS[dindx][usize::from(plural)];
            let line = Messages::fire_destroys(&name, dindx, how, plural, self.locale);
            say(events, &line);
        }
        self.setnotworn(obj);
        self.delobj(obj, events);
        true
    }

    /// `fire_damage` of a container or a statue: it resists, or burns up and
    /// its contents fall out.
    // C: trap.c fire_damage
    fn fire_burns_box(
        &mut self,
        obj: ItemId,
        force: bool,
        at: Coord,
        in_sight: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let chance = match self.otyp(obj) {
            Some(K::STATUE | K::ICE_BOX) => return false, // immune
            Some(K::CHEST) => 40,
            Some(K::LARGE_BOX) => 30,
            _ => 20,
        };
        if !force && self.player_luck + 5 > self.rn2(chance) as i32 {
            return false;
        }
        // container is burnt up - dump contents out
        if in_sight {
            let name = self.yname2_observe(obj);
            say(events, &Messages::box_catches_fire(&name, self.locale));
        }
        let contents = self.arena.items_in_container(obj);
        if in_sight && !contents.is_empty() {
            say(events, FloorLine::ContentsFallOut.text(self.locale));
        }
        for otmp in contents {
            self.arena.set_location(otmp, ItemLocation::Limbo);
            if !self.flooreffects(otmp, at, "", events) {
                self.place_object_with(otmp, at, events);
            }
        }
        self.setnotworn(obj);
        self.delobj(obj, events);
        true
    }

    /// C `fire_damage_chain(chain, force, here, x, y)`: `fire_damage` of each
    /// of `chain` (the list says itself what C's `here` tells); how many are
    /// gone.
    // C: trap.c fire_damage_chain
    pub(crate) fn fire_damage_chain(
        &mut self,
        chain: &[ItemId],
        force: bool,
        _here: bool,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        // erode_obj() relies on bhitpos if target objects aren't carried by
        // the hero or a monster, to check visibility controlling feedback
        self.attack.bhitpos = Some(at);
        let mut num = 0;
        for &obj in chain {
            if self.arena.items.contains_key(obj) && self.fire_damage(obj, force, at, events) {
                num += 1;
            }
        }
        if num != 0 && self.blind() && !self.couldsee(at) {
            say(events, FloorLine::SmellSmoke.text(self.locale));
        }
        num
    }

    /// C `lava_damage(obj, x, y)`: `obj` was thrown or dropped into lava,
    /// worse than mere fire. True when it is gone.
    // C: trap.c lava_damage
    pub(crate) fn lava_damage(
        &mut self,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (otyp, ocls) = (self.otyp(obj), self.oclass(obj));
        // the Amulet, invocation items, and Rider corpses are never destroyed
        // (let Book of the Dead fall through to fire_damage() for feedback)
        if self.obj_resists(obj, 0, 0) && otyp != Some(K::SPE_BOOK_OF_THE_DEAD) {
            return false;
        }
        // liquid, wax, veggy, flesh, paper (except for scrolls and books),
        // cloth, leather, wood and bone, unless fireproof or not empty
        let burns = self.material(obj) < Material::DragonHide
            && !matches!(ocls, Some(ItemClass::Scroll | ItemClass::Spellbook))
            && self.oc_oprop(obj) != Some(Prop::FireRes)
            && !matches!(otyp, Some(K::WAN_FIRE | K::FIRE_HORN))
            && !self.arena.items[obj].proofed
            && !self.has_contents(obj);
        if !burns {
            return self.fire_damage(obj, true, at, events);
        }
        if self.cansee(at) {
            let line = if self.attack.thrownobj == Some(obj) || self.attack.kickedobj == Some(obj) {
                Messages::it_burns_up(self.is_plural(obj), self.locale)
            } else {
                let name = self.doname_observe(obj);
                Messages::sees_hit_lava(self.you_see(), &name, self.locale)
            };
            say(events, &line);
        }
        if self.is_carried(obj) {
            self.remove_worn_item(obj, events); // shouldn't happen
            self.useupall(obj);
        } else {
            self.delobj(obj, events);
        }
        true
    }

    /// C `pot_acid_damage(obj, in_invent, described)`: water makes a potion
    /// of acid explode; `described` when the line before named it.
    // C: trap.c pot_acid_damage
    fn pot_acid_damage(
        &mut self,
        obj: ItemId,
        (in_invent, described): (bool, bool),
        ctx: &mut AcidCtx,
        events: &mut Vec<GameEvent>,
    ) {
        if self.blind() && !in_invent {
            self.arena.items[obj].obj.dknown = false;
        }
        let one = self.arena.items[obj].quantity == 1;
        let dknown = self.arena.items[obj].obj.dknown;
        let booms = match dknown {
            true => &mut ctx.dkn_boom,
            false => &mut ctx.unk_boom,
        };
        let exploded = ctx.ctx_valid && *booms > 0;
        if ctx.ctx_valid {
            *booms += 1;
        }
        let line = if described {
            // don't re-describe the potion after "The grease washes off"
            Messages::the_potion_explodes(!one, self.locale)
        } else {
            let name = self.simpleonames(obj);
            Messages::acid_explodes(&name, exploded, one, self.locale)
        };
        say(events, &line);
        self.setnotworn(obj);
        self.delobj(obj, events);
        // not modelled: update_inventory, the frontends draw every step (interface)
    }

    /// C `water_damage(obj, ostr, force)`: `obj` gets wet, `force` without the
    /// luck that may save it; `ostr` names it instead of `cxname`. Returns
    /// C's `ER_*`.
    // C: trap.c water_damage
    pub(crate) fn water_damage(
        &mut self,
        obj: Option<ItemId>,
        ostr: Option<&str>,
        force: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        match obj {
            // outside a chain C's acid_ctx is not valid
            Some(obj) => self.water_damage_in(obj, ostr, force, &mut AcidCtx::default(), events),
            None => ER_NOTHING,
        }
    }

    /// [`Self::water_damage`] in a chain, whose potions of acid `ctx` counts.
    // C: trap.c water_damage
    fn water_damage_in(
        &mut self,
        obj: ItemId,
        ostr: Option<&str>,
        force: bool,
        ctx: &mut AcidCtx,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let in_invent = self.is_carried(obj);
        // not modelled: splash_lit, a lit lamp the water puts out (M7)
        let ostr = ostr.map_or_else(|| self.cxname_observe(obj), str::to_string);
        let otyp = self.otyp(obj);
        let item = &self.arena.items[obj];
        let spe = i32::from(item.enchantment);
        let cursed = item.buc == Buc::Cursed;
        if otyp == Some(K::CAN_OF_GREASE) && spe > 0 {
            return ER_NOTHING;
        } else if otyp == Some(K::TOWEL) && spe < 7 {
            // a negative change induces a reverse increment
            let amt = -(self.rnd((7 - spe) as u32) as i32);
            self.wet_a_towel(obj, amt, true, events);
            return ER_NOTHING;
        } else if item.obj.greased {
            return self.water_meets_grease(obj, in_invent, ctx, events);
        }
        let proof = otyp.is_some_and(waterproof_container);
        if otyp.is_some_and(is_container) && (!proof || (cursed && self.rn2(3) == 0)) {
            if in_invent {
                // not modelled: gm.mentioned_water, dipping's (M7)
                say(events, &Messages::water_gets_into(&ostr, true, self.locale));
            }
            let contents = self.arena.items_in_container(obj);
            // C resets acid_ctx for the inner chain, but only if there is one
            if !contents.is_empty() {
                self.water_damage_chain(&contents, false, events);
                *ctx = AcidCtx::default();
            }
            return ER_DAMAGED; // contents were damaged
        } else if proof {
            if in_invent && !self.blind() && !self.plight.uinwater {
                say(
                    events,
                    &Messages::water_gets_into(&ostr, false, self.locale),
                );
                // if an oilskin sack, discover it
                self.makeknown_obj(obj);
            }
            return ER_DAMAGED; // not actually damaged; the water is spent
        } else if !force && self.player_luck + 5 > self.rn2(20) as i32 {
            return ER_NOTHING;
        }
        match self.oclass(obj) {
            Some(ItemClass::Scroll) => self.water_blanks(obj, &ostr, K::SCR_BLANK_PAPER, events),
            Some(ItemClass::Spellbook) => self.water_blanks(obj, &ostr, K::SPE_BLANK_PAPER, events),
            Some(ItemClass::Potion) => self.water_meets_potion(obj, &ostr, ctx, events),
            _ => self.erode_obj(obj, Some(&ostr), ErodeType::Rust, 0, events) as i32, // EF_NONE
        }
    }

    /// `water_damage` of a greased object: the grease may wash off, and a
    /// potion of acid without it always explodes.
    // C: trap.c water_damage
    fn water_meets_grease(
        &mut self,
        obj: ItemId,
        in_invent: bool,
        ctx: &mut AcidCtx,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if self.rn2(2) == 0 {
            self.arena.items[obj].obj.greased = false;
            if in_invent {
                let name = self.yname_observe(obj);
                say(events, &Messages::grease_washes_off(&name, self.locale));
            }
            if self.otyp(obj) == Some(K::POT_ACID) {
                self.pot_acid_damage(obj, (in_invent, in_invent), ctx, events);
                return ER_DESTROYED;
            }
        }
        ER_GREASED
    }

    /// `water_damage` of a scroll or a book: it fades to `blank`.
    // C: trap.c water_damage
    fn water_blanks(
        &mut self,
        obj: ItemId,
        ostr: &str,
        blank: K,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let otyp = self.otyp(obj);
        if otyp == Some(blank) || otyp == Some(K::SCR_MAIL) {
            return ER_NOTHING;
        } else if otyp == Some(K::SPE_BOOK_OF_THE_DEAD) {
            // note: the Book of the Dead can't be contained or buried
            if self.get_obj_location(obj).is_some_and(|at| self.cansee(at)) {
                let book = self.the_xname_observe(obj);
                say(events, &Messages::book_smokes(&book, true, self.locale));
            }
            return ER_NOTHING;
        }
        if self.is_carried(obj) {
            let plural = self.is_plural(obj);
            say(events, &Messages::paper_fades(ostr, plural, self.locale));
        }
        self.set_otyp(obj, blank);
        let item = &mut self.arena.items[obj];
        item.obj.dknown = false;
        if blank == K::SCR_BLANK_PAPER {
            item.enchantment = 0;
        }
        // not modelled: spestudied, which the engine's books do not count (M7)
        if otyp == Some(K::SPE_NOVEL) {
            // blank_novel(): the title is gone, and a blank book weighs more
            self.oname(obj, "");
            self.container_weight(obj);
        }
        ER_DAMAGED
    }

    /// `water_damage` of a potion: it dilutes, then becomes water; acid
    /// explodes.
    // C: trap.c water_damage
    fn water_meets_potion(
        &mut self,
        obj: ItemId,
        ostr: &str,
        ctx: &mut AcidCtx,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let in_invent = self.is_carried(obj);
        let further = self.arena.items[obj].obj.odiluted;
        if self.otyp(obj) == Some(K::POT_ACID) {
            self.pot_acid_damage(obj, (in_invent, false), ctx, events);
            return ER_DESTROYED;
        } else if !further && self.otyp(obj) == Some(K::POT_WATER) {
            return ER_NOTHING;
        }
        if in_invent {
            say(
                events,
                &Messages::potion_dilutes(ostr, further, self.locale),
            );
        }
        if further {
            self.set_otyp(obj, K::POT_WATER);
            let item = &mut self.arena.items[obj];
            item.obj.dknown = false;
            item.buc = Buc::Uncursed;
        }
        self.arena.items[obj].obj.odiluted = !further;
        ER_DAMAGED
    }

    /// C `water_damage_chain(obj, here)`: `water_damage` of each of `chain`,
    /// whose list says itself what C's `here` tells.
    // C: trap.c water_damage_chain
    pub(crate) fn water_damage_chain(
        &mut self,
        chain: &[ItemId],
        _here: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(&first) = chain.first() else { return };
        let mut ctx = AcidCtx {
            ctx_valid: true,
            ..AcidCtx::default()
        };
        // bhitpos may be in use up the call stack
        let save_bhitpos = self.attack.bhitpos;
        if let Some(at) = self.contained_location(first) {
            self.attack.bhitpos = Some(at);
        }
        for &obj in chain {
            if self.arena.items.contains_key(obj) {
                self.water_damage_in(obj, None, false, &mut ctx, events);
            }
        }
        self.attack.bhitpos = save_bhitpos;
    }

    /// C `get_obj_location(obj, &x, &y, CONTAINED_TOO)`.
    // C: zap.c get_obj_location
    fn contained_location(&self, mut obj: ItemId) -> Option<Coord> {
        while let ItemLocation::InContainer(outer) = self.arena.items[obj].location {
            obj = outer;
        }
        self.get_obj_location(obj)
    }

    /// C `wet_a_towel(obj, amt, verbose)`: a towel's wetness becomes `amt`,
    /// or grows by `-amt`.
    // C: weapon.c wet_a_towel
    pub(crate) fn wet_a_towel(
        &mut self,
        obj: ItemId,
        amt: i32,
        verbose: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let spe = i32::from(self.arena.items[obj].enchantment);
        let newspe = if amt <= 0 { spe - amt } else { amt };
        // new state is only reported if it's an increase
        if newspe > spe && verbose {
            let who = match self.arena.items[obj].location {
                ItemLocation::CarriedBy(m) if m == self.player_id => {
                    Some(self.yobjnam2_observe(obj, None))
                }
                ItemLocation::CarriedBy(m) if self.canseemon(&self.arena.actors[m]) => {
                    let who = s_suffix(&monnam_cap(&self.monster_view(m), self.locale));
                    Some(format!("{who} {}", self.xname_observe(obj)))
                }
                _ => None,
            };
            if let Some(who) = who {
                let line = Messages::towel_gets_wet(&who, newspe, spe == 0, self.locale);
                say(events, &line);
            }
        }
        // finish_towel_change(): between 0 (dry) and 7
        // not modelled: gu.unweapon of a towel in hand, "you begin bashing" (M7)
        self.arena.items[obj].enchantment = newspe.clamp(0, 7) as _;
    }

    // not modelled: catch_lit, which lights the lamps of `chain` (M7)
    // C: trap.c ignite_items
    #[allow(clippy::ptr_arg)] // catch_lit's events
    pub(crate) fn ignite_items(&mut self, _chain: &[ItemId], _events: &mut Vec<GameEvent>) {}
}

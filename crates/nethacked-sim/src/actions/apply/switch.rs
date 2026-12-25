//! `doapply`'s switch on what is applied (C apply.c).

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Coord, ItemClass};

use crate::events::GameEvent;
use crate::identify::is_container;
use crate::music::is_instrument;
use crate::weapon::is_pole;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `doapply`'s switch: whether the time is spent now (not while she is
    /// asked: the answer spends it), or `None` where C returns before its end.
    // C: part of `doapply` (apply.c)
    pub(super) fn apply_tool(&mut self, id: ItemId, events: &mut Vec<GameEvent>) -> Option<bool> {
        match self.arena.items.get(id)?.class {
            ItemClass::Wand => {
                if self.do_break_wand(id, events) != 0 {
                    self.scheduler.hero_act(NORMAL_SPEED);
                }
                None
            }
            ItemClass::Spellbook => Some(self.flip_through_book(id, events)),
            // C flip_coin's ECMD_TIME
            ItemClass::Coin => Some(self.flip_coin(events)),
            _ => self.apply_kind(id, events),
        }
    }

    // C: part of `doapply` (apply.c)
    fn apply_kind(&mut self, id: ItemId, events: &mut Vec<GameEvent>) -> Option<bool> {
        let here = self.hero_coord();
        // C: On_stairs too, for the bell (apply.c:1209) and the candles (:1361)
        let on_vs = self.invocation_pos(here) && self.stairway_at(here).is_none();
        match self.otyp(id) {
            Some(K::BLINDFOLD | K::LENSES) => self.apply_eyewear(id, events),
            Some(K::CREAM_PIE) => return Some(self.use_cream_pie(id, events)),
            Some(K::LUMP_OF_ROYAL_JELLY) => return Some(self.use_royal_jelly(id, events)),
            Some(K::BULLWHIP) => return Some(self.use_whip(id, events)),
            Some(K::GRAPPLING_HOOK) => return Some(self.use_grapple(id, events)),
            Some(k) if k != K::BAG_OF_TRICKS && is_container(k) => {
                self.apply_container(id, events);
                return Some(false);
            }
            Some(K::BAG_OF_TRICKS) => {
                self.bagotricks(id, false, events);
            }
            Some(K::CAN_OF_GREASE) => return Some(self.use_grease(id, events)),
            Some(K::SKELETON_KEY | K::LOCK_PICK | K::CREDIT_CARD) => {
                // she is asked for a direction
                let at = Coord::new_unchecked(0, 0);
                return Some(self.pick_lock(id, at, None, events) != 0);
            }
            Some(K::TINNING_KIT) => self.use_tinning_kit(id, events),
            Some(K::LEASH) => return Some(self.use_leash(id, events)),
            Some(K::SADDLE) => return Some(self.use_saddle(id, events)),
            Some(K::MAGIC_WHISTLE) => self.use_magic_whistle(id, events),
            Some(K::TIN_WHISTLE) => self.use_whistle(id, events),
            Some(K::EUCALYPTUS_LEAF) => self.apply_leaf(id, events),
            Some(K::STETHOSCOPE) => return Some(self.use_stethoscope(id, events)),
            Some(K::MIRROR) => return Some(self.use_mirror(id) != 0),
            Some(K::BELL | K::BELL_OF_OPENING) => self.use_bell(id, on_vs, events),
            Some(K::CANDELABRUM_OF_INVOCATION) => self.use_candelabrum(id, on_vs, events),
            Some(K::TALLOW_CANDLE | K::WAX_CANDLE) => return Some(self.use_candle(id, events)),
            Some(K::OIL_LAMP | K::MAGIC_LAMP | K::BRASS_LANTERN) => self.use_lamp(id, events),
            Some(K::POT_OIL) => self.light_cocktail(id, events),
            Some(K::EXPENSIVE_CAMERA) => return Some(self.use_camera(id, events) != 0),
            Some(K::TOWEL) => return Some(self.use_towel(id, events)),
            Some(K::CRYSTAL_BALL) => self.use_crystal_ball(id, events),
            Some(K::MAGIC_MARKER) => return Some(self.dowrite(id, events)),
            Some(K::TIN_OPENER) => {
                self.use_tin_opener(id, events);
                return Some(false); // it spends its own time
            }
            Some(K::FIGURINE) => return Some(self.use_figurine(id, events)),
            Some(K::UNICORN_HORN) => self.use_unicorn_horn(Some(id), events),
            Some(k) if is_instrument(k) => return Some(self.do_play_instrument(id, events)),
            Some(K::HORN_OF_PLENTY) => _ = self.hornoplenty(id, None, events),
            Some(K::LAND_MINE | K::BEARTRAP) => self.use_trap(id, events),
            Some(K::FLINT | K::LUCKSTONE | K::LOADSTONE | K::TOUCHSTONE) => {
                return Some(self.use_stone(id, events))
            }
            Some(K::BANANA) if self.hallucination() => {
                say(events, Messages::banana_rings(self.locale));
            }
            _ => return self.apply_weapon(id, events),
        }
        Some(true)
    }

    /// A polearm, a pick, an axe, or nothing that can be applied.
    // C: part of `doapply` (apply.c)
    fn apply_weapon(&mut self, id: ItemId, events: &mut Vec<GameEvent>) -> Option<bool> {
        if self.weapon_obj(id).is_some_and(|w| is_pole(&w)) {
            return Some(self.use_pole(id, false, events));
        }
        if self.is_pick(id) || self.is_axe(id) {
            return Some(self.use_pick_axe(id, events));
        }
        say(events, Messages::dont_know_how_to_use_that(self.locale));
        None
    }

    /// A blessed eucalyptus leaf is a magic whistle, whose blessing may wear
    /// off.
    // C: part of `doapply` (apply.c)
    fn apply_leaf(&mut self, id: ItemId, events: &mut Vec<GameEvent>) {
        if self.arena.items[id].buc != Buc::Blessed {
            return self.use_whistle(id, events);
        }
        self.use_magic_whistle(id, events);
        if self.rn2(49) == 0 {
            if !self.blind() {
                let who = self.yobjnam2_observe(id, None);
                let line = Messages::yobjnam2_glows(&who, self.is_plural(id), self.locale);
                say(events, &Messages::glows_brown(&line, self.locale));
                self.arena.items[id].obj.bknown = true;
            }
            self.unbless(id);
        }
    }
}

//! Dipping into oil, and the horn or gem that changes the potion it is
//! dipped into (C `potion_dip`'s last branches).

use nethacked_arena::ItemId;
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{attack_tables::EXPL_FIERY, item_skill_id, ItemKindId as K, Prop};
use nethacked_i18n::{LessWorn, Messages};
use nethacked_types::{Buc, ItemClass};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::shk::COST_NUTRLZ;
use crate::weapon::{is_ammo, is_weptool};
use crate::world::{say, SimulationWorld};

/// The kind of C's `explode(x, y, 11, ..., 0, EXPL_FIERY)`: a spell of fire.
const LAMP_BLAST: i32 = 11;

impl SimulationWorld {
    /// `potion_dip` into oil that is lit or cursed, or of a weapon: whether
    /// the oil is used up.
    // C: potion.c potion_dip
    pub(super) fn oil_on_weapon(
        &mut self,
        obj: ItemId,
        potion: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.otyp(potion) != Some(K::POT_OIL) {
            return false;
        }
        let class = self.arena.items[obj].class;
        let skill = self.otyp(obj).and_then(item_skill_id);
        let oil = &self.arena.items[potion];
        let mut wisx = false;
        if oil.obj.lamplit {
            self.fire_damage(obj, true, self.hero_coord(), events);
        } else if oil.buc == Buc::Cursed {
            let fingers = self.fingers_or_gloves();
            say(events, &Messages::potion_spills(&fingers, self.locale));
            let glib = (self.uprop(Prop::Glib).intrinsic & TIMEOUT) as i32;
            let more = self.d(2, 10) as i32;
            self.make_glib(glib + more, events);
        } else if class != ItemClass::Weapon && !is_weptool(class, skill) {
            return false; // the cases that follow are of weapons
        } else {
            wisx = self.oil_mends(obj, is_ammo(class, skill), events);
        }
        self.exercise(Attr::Wis, wisx, events);
        if self.arena.items[potion].obj.dknown {
            self.makeknown(K::POT_OIL);
        }
        self.useup(potion);
        true
    }

    /// Oil removes rust and corrosion, but doesn't unburn or repair cracks,
    /// and an arrow is not repaired: whether it mended `obj`.
    // C: potion.c potion_dip
    fn oil_mends(&mut self, obj: ItemId, ammo: bool, events: &mut Vec<GameEvent>) -> bool {
        let item = &self.arena.items[obj];
        let prone = self.damageable(item.class, self.otyp(obj));
        let (rust, corroded) = (item.erosion, item.obj.oeroded2);
        let (plural, blind, loc) = (self.is_plural(obj), self.blind(), self.locale);
        let who = self.yname2_observe(obj);
        let what = match (rust > 0, corroded > 0) {
            _ if ammo || !(prone.rustprone || prone.corrodeable) => None,
            (false, false) => None,
            (true, true) => Some(LessWorn::Both),
            (true, false) => Some(LessWorn::Rusty),
            (false, true) => Some(LessWorn::Corroded),
        };
        let Some(what) = what else {
            // uses up potion, doesn't set obj->greased
            say(events, &Messages::oily_sheen(&who, plural, blind, loc));
            return false;
        };
        let line = Messages::less_worn(&who, plural, blind, what, loc);
        say(events, &line);
        let item = &mut self.arena.items[obj];
        item.erosion = rust.saturating_sub(1);
        item.obj.oeroded2 = corroded.saturating_sub(1);
        true
    }

    /// `potion_dip` of an oil lamp into oil. A magic lamp can be filled too,
    /// so that nobody tells it by that.
    // C: potion.c potion_dip
    pub(super) fn oil_into_lamp(
        &mut self,
        obj: ItemId,
        potion: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let lamp = matches!(self.otyp(obj), Some(K::OIL_LAMP | K::MAGIC_LAMP));
        if !lamp || self.otyp(potion) != Some(K::POT_OIL) {
            return false;
        }
        let oil = self.arena.items[potion].obj.clone();
        // turn off engine before fueling, turn off fuel too :-)
        if self.arena.items[obj].obj.lamplit || oil.lamplit {
            self.useup(potion);
            let dam = self.d(6, 6) as i32;
            self.explode(self.hero_coord(), LAMP_BLAST, dam, 0, EXPL_FIERY, events);
            self.exercise(Attr::Wis, false, events);
            return true;
        }
        // adding oil to an empty magic lamp renders it into an oil lamp
        if self.otyp(obj) == Some(K::MAGIC_LAMP) && self.arena.items[obj].enchantment == 0 {
            self.set_otyp(obj, K::OIL_LAMP);
            self.arena.items[obj].obj.age = 0;
        }
        if self.arena.items[obj].obj.age > 1000 {
            let who = self.yname2_observe(obj);
            let line = Messages::lamp_is_full(&who, self.is_plural(obj), self.locale);
            say(events, &line);
        } else {
            let what = self.yname_observe(obj);
            say(events, &Messages::fill_with_oil(&what, self.locale));
            self.check_unpaid(potion, events); // Yendorian Fuel Tax
                                               // burns more efficiently in a lamp than in a bottle
            let age = &mut self.arena.items[obj].obj.age;
            let part = if oil.odiluted { 3 } else { 4 };
            *age = (*age + part * oil.age / 2).min(1500);
            self.useup(potion);
            self.exercise(Attr::Wis, true, events);
        }
        if oil.dknown {
            self.makeknown(K::POT_OIL);
        }
        self.arena.items[obj].enchantment = 1;
        true
    }

    /// `potion_dip` of a unicorn's horn or an amethyst, which change the
    /// potion: one of a stack is split off for it.
    // not modelled: hcolor's random color of a hallucinating hero (M8)
    // C: potion.c potion_dip
    pub(super) fn horn_changes_potion(
        &mut self,
        obj: ItemId,
        potion: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if !matches!(self.otyp(obj), Some(K::UNICORN_HORN | K::AMETHYST)) {
            return false;
        }
        let Some(mixture) = self.mixtype(obj, potion) else {
            return false;
        };
        let old = self.arena.items[potion].clone();
        let old_kind = self.otyp(potion).filter(|_| old.obj.dknown);
        let of_many = old.quantity > 1;
        let single = match of_many {
            true => self.splitobj(potion, 1),
            false => potion,
        };
        self.costly_alteration(single, COST_NUTRLZ, events);
        self.set_otyp(single, mixture);
        let water = mixture == K::POT_WATER;
        let horn_cursed = self.arena.items[obj].buc == Buc::Cursed;
        let item = &mut self.arena.items[single];
        item.buc = match horn_cursed && !water {
            true => Buc::Cursed,
            false => Buc::Uncursed,
        };
        if water {
            item.obj.odiluted = false; // else left as it is
        }
        item.obj.bknown = false;
        item.obj.dknown = false; // provisionally
        if !self.blind() {
            if !self.hallucination() {
                self.observe_object(single);
            }
            let clears = water && self.arena.items[single].obj.dknown;
            let old_look = old_kind.and_then(|k| self.oc_descr(k));
            let new = self.oc_descr(mixture).filter(|_| !clears);
            let line = Messages::dipped_potion_turns(old_look, of_many, new, self.locale);
            say(events, &line);
            // C's docall of a fake object of the old type: trycall's terms
            self.trycall_used(&old);
        }
        self.hold_potion(single, true, events);
        true
    }
}

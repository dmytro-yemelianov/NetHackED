//! The alternate weapon and two-weapon combat (C `wield.c`): `x`, `X`,
//! `can_twoweapon` and its drop.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::{ac::ArmorSlot, energy::NORMAL_SPEED};
use nethacked_data::{props::intrinsic::TIMEOUT, AttackType, ItemKindId as K, Prop};
use nethacked_i18n::Messages;
use nethacked_types::Buc;

use super::twoweapok;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `x`: swap the wielded and the alternate weapon.
    // C: wield.c doswapweapon
    pub(crate) fn swap_weapon(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.doswapweapon(&mut events) {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// Returns whether time passes. Not modelled: `gm.multi = 0` (no
    /// repeat count).
    // C: wield.c doswapweapon
    pub(crate) fn doswapweapon(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.cantwield() {
            say(events, Messages::dont_be_ridiculous(self.locale));
            return false;
        }
        if self.welded_learn(self.uwep()) {
            self.weldmsg(self.uwep(), events);
            return false;
        }
        // Unwield your current secondary weapon
        let oldwep = self.uwep();
        let oldswap = self.uswapwep();
        self.set_uswapwep(None);
        // Set your new primary weapon
        let result = self.ready_weapon(oldswap, events);
        // Set your new secondary weapon
        if self.uwep() == oldwep {
            // Wield failed for some reason
            self.set_uswapwep(oldswap);
        } else {
            self.set_uswapwep(oldwep);
            match self.uswapwep() {
                Some(id) => {
                    let line = self.prinv(None, id, None);
                    say(events, &line);
                }
                None => say(events, Messages::no_secondary_weapon(self.locale)),
            }
        }
        if self.worn().twoweap() && !self.can_twoweapon(events) {
            self.untwoweapon(events);
        }
        result
    }

    /// `X`: two-weapon combat on or off. Turning it on takes a turn only
    /// when `rnd(20) > ACURR(A_DEX)`.
    // C: wield.c dotwoweapon
    pub(crate) fn two_weapon(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        // You can always toggle it off
        if self.worn().twoweap() {
            say(&mut events, Messages::twoweapon_toggled(false, self.locale));
            self.set_twoweap(false);
            // not modelled: update_inventory, frontends draw every step
            return events;
        }
        // May we use two weapons?
        if self.can_twoweapon(&mut events) {
            // Success!
            say(&mut events, Messages::twoweapon_toggled(true, self.locale));
            self.set_twoweap(true);
            if self.rnd(20) as i32 > self.acurr(Attr::Dex) {
                self.scheduler.hero_act(NORMAL_SPEED);
            }
        }
        events
    }

    /// Whether the hero can fight with two weapons now, saying why not in
    /// C's order. A cursed (or, while Glib, any) alternate weapon slips
    /// from the left hand.
    // C: wield.c can_twoweapon
    pub(crate) fn can_twoweapon(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let (uwep, uswapwep) = (self.uwep(), self.uswapwep());
        let (Some(wep), Some(swap)) = (uwep, uswapwep) else {
            if self.could_twoweap() {
                let line = Messages::hand_empty(uwep.is_some(), uswapwep.is_some(), self.locale);
                say(events, line);
            } else {
                self.say_cannot_twoweap_form(events);
            }
            return false;
        };
        if !self.could_twoweap() {
            self.say_cannot_twoweap_form(events);
            return false;
        }
        let (w, s) = (self.weapon_obj(wep), self.weapon_obj(swap));
        let (Some(w), Some(s)) = (w, s) else {
            return false;
        };
        if !twoweapok(&w) || !twoweapok(&s) {
            let (otmp, primary) = if !twoweapok(&w) {
                (wep, true)
            } else {
                (swap, false)
            };
            let o = self.obj_name_observe(otmp);
            say(
                events,
                &Messages::not_suitable_weapon(o.obj(), o.whose(), primary, self.locale),
            );
        } else if w.bimanual || s.bimanual {
            let otmp = if w.bimanual { wep } else { swap };
            let o = self.obj_name_observe(otmp);
            say(
                events,
                &Messages::not_one_handed(o.obj(), o.whose(), self.locale),
            );
        } else if self.worn_in(ArmorSlot::Shield).is_some() {
            say(events, Messages::twoweapon_with_shield(self.locale));
        } else if s.artifact.is_some() {
            let o = self.obj_name_observe(swap);
            say(
                events,
                &Messages::resists_held_second(o.obj(), o.whose(), self.locale),
            );
        } else if s.otyp == Some(K::CORPSE) && self.cant_wield_corpse(swap, events) {
            // nothing
        } else if self.glib() || self.item_buc(swap) == Buc::Cursed {
            if !self.glib() {
                self.set_bknown(swap, true);
            }
            self.drop_uswapwep(events);
        } else {
            return true;
        }
        false
    }

    /// `can_twoweapon`'s first refusal.
    fn say_cannot_twoweap_form(&self, events: &mut Vec<GameEvent>) {
        let role = self
            .hero
            .polymorph
            .is_none()
            .then_some(self.role_name.as_str());
        say(events, &Messages::cannot_twoweapon_form(role, self.locale));
    }

    /// C `could_twoweap(gy.youmonst.data)`: the form has more than one
    /// weapon attack.
    fn could_twoweap(&self) -> bool {
        self.youmonst_data().is_some_and(|d| {
            d.attacks
                .iter()
                .take(3)
                .filter(|a| a.at == AttackType::Weapon)
                .count()
                > 1
        })
    }

    /// C `Glib`: slippery fingers.
    fn glib(&self) -> bool {
        self.uprop(Prop::Glib).intrinsic & TIMEOUT != 0
    }

    fn item_buc(&self, id: ItemId) -> Buc {
        self.arena.items.get(id).map_or(Buc::Uncursed, |i| i.buc)
    }

    /// The alternate weapon slips from the left hand to the floor.
    // C: wield.c drop_uswapwep
    fn drop_uswapwep(&mut self, events: &mut Vec<GameEvent>) {
        let Some(obj) = self.uswapwep() else {
            return;
        };
        let cursed = self.item_buc(obj) == Buc::Cursed;
        let o = self.obj_name_observe(obj);
        let line = Messages::uswapwep_drops(
            o.obj(),
            o.whose(),
            cursed,
            self.worn().twoweap(),
            self.locale,
        );
        say(events, &line);
        self.dropx(obj, events);
    }

    /// C `dropx(obj)`: out of the inventory (and its slot) onto the floor,
    /// then `dropz`'s `encumber_msg`. Not modelled: `ship_object` (a hole
    /// or trap door, M6), `doaltarobj` (M4), `dropz`'s water and shop
    /// cases (M5/M6).
    // C: do.c dropx
    pub(crate) fn dropx(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        self.setnotworn(obj);
        let at = self.hero_coord();
        if let Some(item) = self.arena.items.get_mut(obj) {
            item.location = ItemLocation::Floor(at);
        }
        events.push(GameEvent::ItemDropped {
            actor: self.player_id,
            item: obj,
        });
        self.encumber_msg(events);
    }

    /// Two-weapon combat ends: "You can no longer wield two weapons at
    /// once."
    // C: wield.c untwoweapon
    pub(crate) fn untwoweapon(&mut self, events: &mut Vec<GameEvent>) {
        if self.worn().twoweap() {
            say(events, Messages::no_longer_twoweap(true, self.locale));
            self.set_twoweap(false);
        }
    }
}

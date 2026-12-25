//! Putting on and removing accessories: C do_wear.c `doputon`,
//! `doremring`, `Blindf_on` and `Blindf_off`. Rings are in `ring.rs`,
//! amulets in `amulet.rs`.

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::RingHand;

use super::Ecmd;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `doputon`: a hero with every slot full is told so; otherwise
    /// `getobj` picked `obj`.
    // C: do_wear.c doputon
    pub(crate) fn doputon(
        &mut self,
        obj: ItemId,
        hand: Option<RingHand>,
        events: &mut Vec<GameEvent>,
    ) -> Ecmd {
        let w = &self.worn;
        let accessories = [w.uleft, w.uright, w.uamul, w.ublindf];
        let armor = [w.uarm, w.uarmu, w.uarmc, w.uarmh, w.uarms, w.uarmg, w.uarmf];
        if accessories.iter().chain(&armor).all(Option::is_some) {
            // not modelled: humanoid(youmonst.data), a form without "ring-" (M7)
            let lenses = self.otyp(w.ublindf.unwrap_or(obj)) == Some(K::LENSES);
            say(events, Messages::puton_full(lenses, self.locale));
            return Ecmd::Ok;
        }
        self.accessory_or_armor_on(obj, hand, events)
    }

    /// C `doremring` (`R`) once `getobj` picked `obj`.
    // C: do_wear.c doremring
    pub(crate) fn doremring(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> Ecmd {
        let w = &self.worn;
        let accessories = [w.uleft, w.uright, w.uamul, w.ublindf];
        if accessories.iter().all(Option::is_none) && w.armor().next().is_none() {
            say(events, Messages::not_wearing_accessories(self.locale));
            return Ecmd::Ok;
        }
        self.armor_or_accessory_off(obj, events)
    }

    /// C `Blindf_on(otmp)`: eyewear on, and the hero's sight may change.
    // C: do_wear.c Blindf_on
    pub(crate) fn blindf_on(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let already_blind = self.blind();
        self.remove_worn_item(otmp, false, events);
        self.setworn_said(Some(otmp), WornMask::W_TOOL, events);
        self.on_msg(otmp, events);
        let loc = self.locale;
        let mut changed = false;
        if self.blind() && !already_blind {
            changed = true;
            // C flags.verbose holds
            say(events, Messages::blindf_on_sight(0, loc));
            // set ball&chain variables before the hero goes blind
            self.set_bc(false);
        } else if already_blind && !self.blind() {
            changed = true;
            // not modelled: u.uroleplay.blind, "For the first time in your
            // life, you can see!" (M8); the Eyes of the Overworld (M7)
            say(events, Messages::blindf_on_sight(1, loc));
        }
        if changed {
            self.toggle_blindness(events);
        }
    }

    /// C `Blindf_off(otmp)`: `None` is C's null `otmp`, the worn eyewear
    /// with no `off_msg`.
    // C: do_wear.c Blindf_off
    pub(crate) fn blindf_off(&mut self, otmp: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let was_blind = self.blind();
        let nooffmsg = otmp.is_none();
        // not modelled: impossible("Blindf_off without eyewear?"), a debug line
        let Some(otmp) = otmp.or(self.worn.ublindf) else {
            return;
        };
        self.worn.takeoff.mask &= !WornMask::W_TOOL.bits();
        let mask = self.worn.owornmask(otmp);
        self.setworn_said(None, mask, events);
        if !nooffmsg {
            self.off_msg(otmp, events);
        }
        let loc = self.locale;
        let mut changed = false;
        if self.blind() {
            if !was_blind {
                changed = true;
                say(events, Messages::blindf_off_sight(1, loc));
                self.set_bc(false);
            } else if self.otyp(otmp) != Some(K::LENSES) {
                say(events, Messages::blindf_off_sight(0, loc));
            }
        } else if was_blind && !self.gulp_blnd_check(events) {
            changed = true; // !Blind
            say(events, Messages::blindf_off_sight(2, loc));
        }
        if changed {
            self.toggle_blindness(events);
        }
    }

    /// C `toggle_blindness`: blindness has just started or just ended. A
    /// blade that glows goes on by feel or by sight; the hero who sees again
    /// looks at what was picked up blind.
    // C: potion.c toggle_blindness
    pub(crate) fn toggle_blindness(&mut self, events: &mut Vec<GameEvent>) {
        let warns = self.uprop(Prop::WarnOfMon).extrinsic & WornMask::W_WEP.bits() != 0;
        let stinging = self.uwep().is_some() && warns;
        self.vision.full_recalc = true;
        self.vision_recalc();
        if !self.blind() {
            self.newsym_monsters_in_view(); // of each square that she sees again
        }
        if self.blind_telepat() || self.h_or_e(Prop::Infravision) || stinging {
            self.see_monsters(events); // also counts EWarn_of_mon monsters
        }
        // "Sting is quivering" when becoming blind or "Sting is glowing" when
        // regaining sight, so that "stops" matches the most recent of the two
        if stinging {
            self.Sting_effects(-1, events);
        }
        if !self.blind() {
            self.learn_unseen_invent(events);
        }
    }
}

//! C do_wear.c `disintegrate_arm` (card Q2, F191): the worn armor that a
//! disintegration breath turns to dust, and its removal.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::ac::ArmorSlot;
use nethacked_i18n::{ArmorDust, Messages, SelfTouch};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// `disintegrate_arm`'s order of the slots, with the line of each.
const ORDER: [(ArmorSlot, ArmorDust); 7] = [
    (ArmorSlot::Cloak, ArmorDust::Cloak),
    (ArmorSlot::Suit, ArmorDust::Suit),
    (ArmorSlot::Shirt, ArmorDust::Shirt),
    (ArmorSlot::Helmet, ArmorDust::Helm),
    (ArmorSlot::Gloves, ArmorDust::Gloves),
    (ArmorSlot::Boots, ArmorDust::Boots),
    (ArmorSlot::Shield, ArmorDust::Shield),
];

impl SimulationWorld {
    /// C `disintegrate_arm(atmp)`: the first worn armor of the cloak, suit,
    /// shirt, helm, gloves, boots and shield that is `atmp` (any, when
    /// `None`) and does not resist turns to dust and is used up; a cloak or
    /// suit that resists keeps what is under it. Returns whether one did.
    // C: do_wear.c disintegrate_arm
    pub(crate) fn disintegrate_arm(
        &mut self,
        atmp: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mut covered = false; // resistedc, resistedsuit
        let mut hit = None;
        for (slot, dust) in ORDER {
            if covered && matches!(slot, ArmorSlot::Suit | ArmorSlot::Shirt) {
                continue;
            }
            let mut resisted = false;
            if let Some(otmp) = self.maybe_destroy_armor(slot, atmp, &mut resisted) {
                hit = Some((otmp, dust));
                break;
            }
            covered |= resisted && matches!(slot, ArmorSlot::Cloak | ArmorSlot::Suit);
        }
        let Some((otmp, dust)) = hit else {
            return false; // could not destroy anything
        };
        if dust == ArmorDust::Suit && self.arena.items[otmp].obj.lamplit {
            // gold dragon scales stop shining before the line: end_burn
            self.end_artifact_light(otmp);
        }
        let name = self.armor_simple_name(otmp);
        let surface = self.surface(self.hero_coord());
        let line = Messages::armor_turns_to_dust(dust, name, surface, self.locale);
        say(events, &line);
        self.wornarm_destroyed(otmp, events);
        // glove loss means wielded weapon will be touched
        if dust == ArmorDust::Gloves {
            self.selftouch(SelfTouch::You, events);
        }
        self.stop_occupation(events);
        true
    }

    /// C `maybe_destroy_armor(armor, atmp, &resisted)`: the armor worn in
    /// `slot` when it is `atmp` (or any) and fails `obj_resists(armor, 0,
    /// 90)`, which sets `resisted`. It is `in_use` until it is gone.
    // C: do_wear.c maybe_destroy_armor
    fn maybe_destroy_armor(
        &mut self,
        slot: ArmorSlot,
        atmp: Option<ItemId>,
        resisted: &mut bool,
    ) -> Option<ItemId> {
        let armor = self.worn_in(slot)?;
        if atmp.is_some_and(|a| a != armor) {
            return None;
        }
        *resisted = self.obj_resists(armor, 0, 90);
        if *resisted {
            return None;
        }
        self.arena.items[armor].obj.in_use = true;
        Some(armor)
    }

    /// C `wornarm_destroyed(wornarm)`: its putting on or taking off stops,
    /// it comes off through its `_off`, and it is used up.
    // C: do_wear.c wornarm_destroyed
    fn wornarm_destroyed(&mut self, wornarm: ItemId, events: &mut Vec<GameEvent>) {
        if self.worn.donning(wornarm) {
            self.worn.cancel_don();
            self.apply_cancel_don();
        }
        let slot = self
            .armcat(wornarm)
            .filter(|s| self.worn_in(*s) == Some(wornarm));
        if let Some(slot) = slot {
            self.slot_off(slot, events);
        }
        // 'wornarm' might be destroyed as a side-effect of xxx_off()
        let you = ItemLocation::CarriedBy(self.player_id);
        if self
            .arena
            .items
            .get(wornarm)
            .is_some_and(|o| o.location == you)
        {
            self.useup(wornarm);
        }
    }
}

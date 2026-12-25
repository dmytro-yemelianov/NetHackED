//! What each object does when she engraves with it (engrave.c
//! `doengrave_sfx_item`).

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{EngraveLine, Messages};
use nethacked_types::{Buc, ItemClass};

use super::{wipes_out, Doengrave, BURN, ENGRAVE, MARK};
use crate::actions::wand::WAND_BACKFIRE_CHANCE;
use crate::events::GameEvent;
use crate::trap::web_fight::is_blade;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The kind of engraving `otmp` makes of itself; `None` leaves the one of
    /// her fingers.
    // C: part of `doengrave_sfx_item`, `doengrave_sfx_item_WAN` (engrave.c)
    pub(super) fn engraves_as(&self, otmp: ItemId) -> Option<i32> {
        match (self.oclass(otmp)?, self.otyp(otmp)) {
            // diamonds & other hard gems, and rings of them, should work
            (ItemClass::Ring | ItemClass::Gem, Some(k)) => self.oc_tough(k).then_some(ENGRAVE),
            (ItemClass::Wand, Some(K::WAN_DIGGING)) => Some(ENGRAVE),
            (ItemClass::Wand, Some(K::WAN_FIRE | K::WAN_LIGHTNING)) => Some(BURN),
            // doesn't dull weapon
            (ItemClass::Weapon, _) if self.is_art(Some(otmp), "ART_FIRE_BRAND") => Some(BURN),
            (ItemClass::Weapon, _) => {
                let blade = self.weapon_obj(otmp).is_some_and(|w| is_blade(&w));
                (blade && !self.welded(Some(otmp)) && self.spe(otmp) > -3).then_some(ENGRAVE)
            }
            (ItemClass::Tool, Some(K::MAGIC_MARKER)) => (self.spe(otmp) > 0).then_some(MARK),
            _ => None,
        }
    }

    /// C `doengrave_sfx_item(de)`: `Err` ends the command, with whether it
    /// took the move.
    // C: engrave.c doengrave_sfx_item
    pub(super) fn doengrave_sfx_item(
        &mut self,
        de: &mut Doengrave,
        events: &mut Vec<GameEvent>,
    ) -> Result<(), bool> {
        let loc = self.locale;
        let Some(otmp) = de.otmp else {
            return Ok(()); // fingers
        };
        let class = self.oclass(otmp);
        if class != Some(ItemClass::Wand) {
            de.kind = self.engraves_as(otmp).unwrap_or(de.kind);
        }
        match class {
            Some(ItemClass::Armor) if self.armcat(otmp) == Some(ArmorSlot::Boots) => {
                de.kind = super::DUST;
            }
            // Objects too large to engrave with
            Some(ItemClass::Armor | ItemClass::Ball | ItemClass::Rock) => {
                say(events, EngraveLine::TooLarge.text(loc));
                de.ptext = false;
            }
            // Objects too silly to engrave with
            Some(ItemClass::Food | ItemClass::Scroll | ItemClass::Spellbook) => {
                let whose = self.yname2_observe(otmp);
                say(events, &Messages::would_get_dirty(&whose, de.frosted, loc));
                de.ptext = false;
            }
            Some(ItemClass::Wand) => return self.engrave_with_wand(de, otmp, events),
            Some(ItemClass::Weapon) => self.engrave_with_weapon(de, otmp, events),
            Some(ItemClass::Tool) if self.worn.ublindf == Some(otmp) => {
                say(events, EngraveLine::BitDifficult.text(loc));
                return Err(false);
            }
            Some(ItemClass::Tool) => match self.otyp(otmp) {
                Some(K::MAGIC_MARKER) if self.spe(otmp) <= 0 => {
                    say(events, EngraveLine::MarkerDriedOut.text(loc));
                }
                Some(K::TOWEL) => self.engrave_with_towel(de, otmp, events),
                _ => {}
            },
            Some(ItemClass::Venom) => say(events, EngraveLine::PoisonPen.text(loc)),
            _ => {}
        }
        Ok(())
    }

    /// A wand loses its charge before the text is asked for: what it is going
    /// to do decides the lines before it, and she may have been told that she
    /// wrested one.
    // C: part of `doengrave_sfx_item` (engrave.c)
    fn engrave_with_wand(
        &mut self,
        de: &mut Doengrave,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Result<(), bool> {
        if self.zappable(otmp, events) {
            self.check_unpaid(otmp, events);
            let cursed = self.arena.items[otmp].buc == Buc::Cursed;
            if cursed && self.rn2(WAND_BACKFIRE_CHANCE) == 0 {
                self.wand_explode(otmp, 0, events);
                return Err(true);
            }
            de.zapwand = true;
            if !self.can_reach_floor(true) {
                de.ptext = false;
            }
            self.doengrave_sfx_item_wan(de, otmp, events);
            return Ok(());
        }
        // failing to wrest one last charge takes time
        de.ptext = false;
        // give feedback here if we won't be getting the "can't reach floor"
        // message below
        if self.can_reach_floor(true) {
            if self.spe(otmp) < 0 {
                de.zapwand = true; // cancelled wand turns to dust
            } else {
                say(events, EngraveLine::WandWornOut.text(self.locale));
            }
        }
        Ok(())
    }

    /// Why a blade only writes in the dust: said of bladed weapons alone.
    // C: part of `doengrave_sfx_item` (engrave.c)
    fn engrave_with_weapon(&mut self, de: &Doengrave, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let blade = self.weapon_obj(otmp).is_some_and(|w| is_blade(&w));
        if !blade || self.is_art(Some(otmp), "ART_FIRE_BRAND") {
            return;
        }
        let loc = self.locale;
        if self.welded(Some(otmp)) {
            let whose = self.yname2_observe(otmp);
            let surface = self.surface(de.at);
            say(events, &Messages::can_only_scratch(&whose, surface, loc));
        } else if self.spe(otmp) <= -3 {
            let who = self.yobjnam2_observe(otmp, None);
            let line = Messages::too_dull_to_engrave(&who, self.is_plural(otmp), loc);
            say(events, &line);
        }
    }

    /// Can't really engrave with a towel.
    // C: part of `doengrave_sfx_item` (engrave.c)
    fn engrave_with_towel(
        &mut self,
        de: &mut Doengrave,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        de.ptext = false;
        if de.oep.is_some_and(|old| !wipes_out(old)) {
            let whose = self.yname2_observe(otmp);
            say(events, &Messages::cant_wipe_out_engraving(&whose, loc));
            return;
        }
        de.dengr = de.oep.is_some();
        if de.dengr && self.arena.items[otmp].enchantment > 0 {
            self.dry_a_towel(otmp, -1, true, events); // C is_wet_towel
        }
        if de.dengr && !self.blind() {
            say(events, EngraveLine::WipeOutHere.text(loc));
        } else {
            let who = self.yobjnam2_observe(otmp, None);
            let line = Messages::gets_dusty(&who, self.is_plural(otmp), de.frosted, loc);
            say(events, &line);
        }
    }
}

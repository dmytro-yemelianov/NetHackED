//! What the hero's form lets her wear, and how the lines of wearing name its
//! hands and fingers (M7c Y2; C do_wear.c, wield.c `empty_handed`).

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::mondata::{humanoid, nohands, nolimbs, slithy, verysmall};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSize};
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::{EmptyHands, FormRefusal, Messages};

use crate::mgear::species::{cantweararm, num_horns, wrapping_allowed};
use crate::trap::parts::Part;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// `dowear`'s and `canwearobj`'s first test: a form too small, or
    /// without hands, for any armor.
    // C: do_wear.c dowear, canwearobj
    pub fn form_wears_no_armor(&self) -> bool {
        let no = |d: &MonsterDef| verysmall(d) || nohands(d);
        self.youmonst_data().is_some_and(no)
    }

    /// Whether a ring stays on her: a form without limbs has no place for it.
    // C: do_wear.c accessory_or_armor_on
    pub fn form_wears_rings(&self) -> bool {
        !self.youmonst_data().is_some_and(nolimbs)
    }

    /// `canwearobj`'s tests of her form that come before any of the slot.
    // C: do_wear.c canwearobj
    pub(super) fn form_refuses_armor(
        &self,
        otmp: ItemId,
        slot: ArmorSlot,
    ) -> Option<FormRefusal<'static>> {
        if self.form_wears_no_armor() {
            return Some(FormRefusal::NoArmor);
        }
        let which = match slot {
            ArmorSlot::Cloak => "cloak",
            ArmorSlot::Shirt => "shirt",
            ArmorSlot::Suit => "suit",
            _ => return None,
        };
        let form = self.youmonst_data().filter(|d| cantweararm(d))?;
        // same exception for cloaks as used in m_dowear()
        let too_big = match self.otyp(otmp) {
            Some(K::MUMMY_WRAPPING) => !wrapping_allowed(form),
            _ => form.size != MonsterSize::Small,
        };
        let refused = slot != ArmorSlot::Cloak || too_big;
        (refused && self.racial_exception(self.player_id, otmp) < 1)
            .then_some(FormRefusal::WillNotFit(which))
    }

    /// `canwearobj`'s tests of her form for a free slot: horns under a
    /// helmet, and feet for boots.
    // C: do_wear.c canwearobj
    pub(super) fn form_refuses_slot(
        &self,
        otmp: ItemId,
        slot: ArmorSlot,
    ) -> Option<FormRefusal<'static>> {
        let form = self.youmonst_data()?;
        match slot {
            // (flimsy exception matches polyself handling)
            ArmorSlot::Helmet if num_horns(form) > 0 && !self.is_flimsy(otmp) => Some(
                FormRefusal::OverHorns(self.helm_simple_name(otmp), num_horns(form)),
            ),
            ArmorSlot::Boots if slithy(form) => Some(FormRefusal::NoFeet),
            ArmorSlot::Boots if form.glyph == 'C' => Some(FormRefusal::Hooves), // S_CENTAUR
            _ => None,
        }
    }

    /// Whether her body takes the armor `otmp`, whatever she wears now, and
    /// nothing holds her feet when it is boots.
    // C: do_wear.c canwearobj
    pub fn form_wears(&self, otmp: ItemId) -> bool {
        self.armcat(otmp).is_some_and(|slot| {
            self.form_refuses_armor(otmp, slot).is_none()
                && self.form_refuses_slot(otmp, slot).is_none()
                && (slot != ArmorSlot::Boots || self.held_foot_refusal().is_none())
        })
    }

    /// C `humanoid(gy.youmonst.data)` of `"ring-"`, and `body_part(FINGER)`.
    pub fn ring_finger(&self) -> (bool, &'static str) {
        let ring = self.youmonst_data().is_none_or(humanoid);
        (ring, self.body_part(self.player_id, Part::Finger))
    }

    /// C `doputon`'s line for one whose every slot is full.
    // C: do_wear.c doputon
    pub fn puton_full_line(&self) -> String {
        let (ring, finger) = self.ring_finger();
        let eyewear = self.worn.ublindf;
        let lenses = eyewear.is_some_and(|id| self.otyp(id) == Some(K::LENSES));
        Messages::puton_full(ring, &makeplural(finger), lenses, self.locale)
    }

    /// C `makeplural(body_part(HAND))`.
    pub fn hands_word(&self) -> String {
        makeplural(self.body_part(self.player_id, Part::Hand))
    }

    /// C `empty_handed()`.
    // C: wield.c empty_handed
    pub fn empty_handed(&self) -> EmptyHands {
        match self.youmonst_data().is_none_or(humanoid) {
            _ if self.worn.uarmg.is_some() => EmptyHands::Gloved,
            true => EmptyHands::Bare,
            false => EmptyHands::Nothing,
        }
    }

    /// `dotakeoff`'s line for a hero who wears nothing.
    // C: do_wear.c dotakeoff
    pub fn nothing_to_take_off(&self) -> &'static str {
        match self.worn.uskin {
            Some(_) => Messages::scales_merged(self.locale),
            None => Messages::not_wearing_armor(self.locale),
        }
    }

    /// `noarmor(TRUE)`: what `[` says of a hero without armor.
    // C: invent.c noarmor
    pub fn no_armor_line(&self) -> String {
        match self.worn.uskin {
            Some(skin) => Messages::armor_embedded(&self.simpleonames(skin), self.locale),
            None => Messages::not_wearing_any_armor(self.locale).into(),
        }
    }
}

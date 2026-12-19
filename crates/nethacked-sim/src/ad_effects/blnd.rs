//! The hero blinded by a monster's attack: the mhitu branch of C uhitm.c
//! `mhitm_ad_blnd`, and the mondata.c `can_blnd` and `resists_blnd` it
//! asks, with the hero as the defender.

use nethacked_arena::ActorRecord;
use nethacked_core::ac::ArmorSlot;
use nethacked_i18n::Messages;
use nethacked_types::AttackType;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mhitm_ad_blnd` with `mdef == &gy.youmonst`: when `can_blnd`,
    /// "<Mon> blinds you!" unless already blind, then `make_blinded(
    /// BlindedTimeout + damage, FALSE)`. The hit deals no damage.
    // C: uhitm.c mhitm_ad_blnd
    pub(super) fn hero_ad_blnd(
        &mut self,
        magr: &ActorRecord,
        aatyp: AttackType,
        dmg: u32,
        events: &mut Vec<GameEvent>,
    ) -> u32 {
        if self.can_blnd_hero(magr, aatyp) {
            if !self.blind() {
                let who = self.mon_nam(magr);
                super::say(events, &Messages::blinds_you(&who, self.locale));
            }
            let t = &mut self.hero.afflictions.transient;
            t.blinded = t.blinded.saturating_add(dmg);
            // not modelled: Your1(vision_clears) under the Eyes of the
            // Overworld (M7); toggle_blindness only redraws (display)
        }
        0
    }

    /// C `can_blnd(magr, &gy.youmonst, aatyp, NULL)`: whether the attack
    /// can blind the hero. Worn eyewear stops a claw; a light-based attack
    /// fails from a cancelled monster or on a hero who resists it.
    // C: mondata.c can_blnd
    fn can_blnd_hero(&self, magr: &ActorRecord, aatyp: AttackType) -> bool {
        // not modelled: haseyes, the eyeless forms, and a raven sparing a
        // raven (polymorph, M7)
        match aatyp {
            AttackType::Explode
            | AttackType::Boom
            | AttackType::Gaze
            | AttackType::Magic
            | AttackType::Breath => !magr.is_cancelled && !self.resists_blnd_hero(),
            // an object is used, and other objects cannot cause blindness yet
            AttackType::Weapon | AttackType::Spit | AttackType::Passive => false,
            // not modelled: u.ucreamed, a cream pie on the face (M5b)
            AttackType::Engulf => !(self.blindfolded() || self.unaware()),
            // e.g. raven: all ublindf, including lenses, protect, and so
            // does a visor, told by the helmet's look in this game
            AttackType::Claw => {
                let visor = |uarmh| self.objdescr_is(uarmh, "visored helmet");
                self.worn.ublindf.is_none() && !self.worn_in(ArmorSlot::Helmet).is_some_and(visor)
            }
            AttackType::Touch | AttackType::Sting if magr.is_cancelled => false,
            _ => true,
        }
    }

    /// C `resists_blnd(&gy.youmonst)`: blind or unaware already.
    // C: mondata.c resists_blnd
    pub(crate) fn resists_blnd_hero(&self) -> bool {
        // not modelled: a form with a blinding explosion or gaze (polymorph,
        // M7), Sunsword and other artifacts (resists_blnd_by_arti, M7)
        self.blind() || self.unaware()
    }
}

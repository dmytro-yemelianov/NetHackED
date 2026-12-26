//! The hero blinded by a monster's attack: the mhitu branch of C uhitm.c
//! `mhitm_ad_blnd`, and the mondata.c `can_blnd` and `resists_blnd` it
//! asks, with the hero as the defender.

use nethacked_arena::{ActorId, ActorRecord, ItemId, ItemLocation};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::mondata::haseyes;
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_data::{MonsterDef, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{AttackType, DamageType};

use crate::engulf::attacktype_fordmg;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mhitm_ad_blnd` with `mdef == &gy.youmonst`: when `can_blnd`,
    /// "<Mon> blinds you!" unless already blind, then `make_blinded(
    /// BlindedTimeout + damage, FALSE)`. The hit deals no damage.
    // C: uhitm.c mhitm_ad_blnd
    pub(crate) fn hero_ad_blnd(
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
            let xtime = self.hero.afflictions.transient.blinded.saturating_add(dmg);
            self.make_blinded(xtime, false, events);
            if !self.blind() {
                // => Eyes of the Overworld
                super::say(events, Messages::vision_quickly_clears(self.locale));
            }
        }
        0
    }

    /// C `can_blnd(magr, mdef, aatyp, NULL)`, for any defender: the hero's
    /// part is [`Self::can_blnd_hero`].
    // C: mondata.c can_blnd
    pub(crate) fn can_blnd(&self, magr: ActorId, mdef: ActorId, aatyp: AttackType) -> bool {
        if mdef == self.player_id {
            return self.can_blnd_hero(&self.arena.actors[magr], aatyp);
        }
        let d = &self.arena.actors[mdef];
        let pa = match magr == self.player_id {
            true => self.youmonst_data(),
            false => self.mdat(magr),
        };
        let raven = |p: Option<&MonsterDef>| p.is_some_and(|p| p.id == Some(Pm::RAVEN));
        let mcan = self.arena.actors[magr].is_cancelled;
        if !self.mdat(mdef).is_some_and(haseyes) || (!d.mon.mcansee && d.mon.mblinded == 0) {
            return false; // no eyes, or mon_perma_blind
        }
        if raven(pa) && raven(self.mdat(mdef)) {
            return false;
        }
        let swallowed = magr == self.player_id && self.plight.uswallow;
        let check_visor = match aatyp {
            AttackType::Explode
            | AttackType::Boom
            | AttackType::Gaze
            | AttackType::Magic
            | AttackType::Breath => return !mcan && !self.resists_blnd_mon(mdef),
            // an object is used, and other objects cannot cause blindness yet
            AttackType::Weapon | AttackType::Spit | AttackType::Passive => return false,
            AttackType::Engulf if d.mon.msleeping => return false,
            AttackType::Claw if swallowed => return false,
            AttackType::Claw => true,
            AttackType::Touch | AttackType::Sting if mcan => return false,
            _ => false,
        };
        let visor = |(id, i): (ItemId, &nethacked_arena::ItemRecord)| {
            i.location == ItemLocation::CarriedBy(mdef)
                && i.obj.owornmask & WornMask::W_ARMH.0 != 0
                && self.objdescr_is(id, "visored helmet")
        };
        !(check_visor && self.arena.items.iter().any(visor))
    }

    /// C `resists_blnd(mon)` of a monster.
    // C: mondata.c resists_blnd
    pub(crate) fn resists_blnd_mon(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon].mon;
        let Some(ptr) = self.mdat(mon) else {
            return true;
        };
        let blinder = |a: &&nethacked_types::Attack| {
            a.ad == DamageType::Blind && matches!(a.at, AttackType::Explode | AttackType::Gaze)
        };
        m.mblinded > 0
            || !m.mcansee
            || !haseyes(ptr)
            || m.msleeping
            || ptr.attacks.iter().any(|a| blinder(&a))
            || self.resists_blnd_by_arti(mon) // Sunsword
    }

    /// C `can_blnd(magr, &gy.youmonst, aatyp, NULL)`: whether the attack
    /// can blind the hero. Worn eyewear stops a claw; a light-based attack
    /// fails from a cancelled monster or on a hero who resists it.
    // C: mondata.c can_blnd
    fn can_blnd_hero(&self, magr: &ActorRecord, aatyp: AttackType) -> bool {
        let raven = |p: Option<&MonsterDef>| p.is_some_and(|p| p.id == Some(Pm::RAVEN));
        let you = self.youmonst_data();
        if !you.is_none_or(haseyes) || (raven(self.ruleset.monster_for_actor(magr)) && raven(you)) {
            return false; // no eyes; a raven spares a raven
        }
        match aatyp {
            AttackType::Explode
            | AttackType::Boom
            | AttackType::Gaze
            | AttackType::Magic
            | AttackType::Breath => !magr.is_cancelled && !self.resists_blnd_hero(),
            // an object is used, and other objects cannot cause blindness yet
            AttackType::Weapon | AttackType::Spit | AttackType::Passive => false,
            AttackType::Engulf => {
                !(self.blindfolded() || self.unaware() || self.plight.ucreamed > 0)
            }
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

    /// C `resists_blnd(&gy.youmonst)`: blind or unaware already, or of a form that
    /// blinds by an explosion or a gaze.
    // C: mondata.c resists_blnd
    pub(crate) fn resists_blnd_hero(&self) -> bool {
        // yellow light, Archon; !dust vortex, !cobra, !raven
        let blinds = |atyp| {
            self.youmonst_data()
                .is_some_and(|d| attacktype_fordmg(d, atyp, Some(DamageType::Blind)).is_some())
        };
        self.blind()
            || self.unaware()
            || blinds(AttackType::Explode)
            || blinds(AttackType::Gaze)
            || self.resists_blnd_by_arti(self.player_id)
    }
}

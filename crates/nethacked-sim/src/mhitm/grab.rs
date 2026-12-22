//! A hold that fails and a blow that erodes the weapon (C mhitm.c
//! `failed_grab`, `rustm`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::unsolid;
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_i18n::{GrabTarget, Messages};
use nethacked_types::{Attack, AttackType as At, DamageType as Ad};

use crate::elements::{ErodeType, EF_GREASE, EF_VERBOSE};
use crate::events::GameEvent;
use crate::monmove::resist::dmgtype;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `failed_grab(magr, mdef, mattk)`: a hold on an unsolid target, or
    /// on a long worm's tail, fails. True when it did.
    // C: mhitm.c failed_grab
    pub fn failed_grab(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let you = self.player_id;
        let pd = if mdef == you {
            self.youmonst_data()
        } else {
            self.mdat(mdef)
        };
        let tailmiss = self.attack.notonhead;
        // hug attack, wrap damage, stick-to damage, digestion damage
        let holds = mattk.at == At::Hug || matches!(mattk.ad, Ad::Wrap | Ad::Sticky | Ad::Digest);
        if !(pd.is_some_and(unsolid) || tailmiss) || !holds {
            return false;
        }
        let seen = self.attack.vis && self.canspotmon(&self.arena.actors[mdef]);
        if seen || magr == you || mdef == you {
            let verb = match mattk.ad {
                Ad::Digest => "gulp",
                Ad::Sticky => "adhere",
                _ => "grab",
            };
            let agr = (magr != you).then(|| self.monster_view(magr));
            let def = match (mdef != you, tailmiss) {
                (false, _) => None,
                (true, false) => Some(self.monster_view(mdef)), // mon_nam
                (true, true) => Some(self.augmented_view(mdef)), // some_mon_nam
            };
            let target = match &def {
                // hero poly'd into long worm can't grow tail
                Some(v) if tailmiss => GrabTarget::Tail(v),
                Some(v) => GrabTarget::Mon(v),
                None => GrabTarget::You,
            };
            let line = Messages::failed_grab(agr.as_ref(), verb, target, self.locale);
            say(events, &line);
        }
        true
    }

    /// C `rustm(mdef, obj)`: a weapon that hits a rusting, corroding or
    /// burning form may erode.
    // C: mhitm.c rustm
    pub(crate) fn rustm(&mut self, mdef: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) {
        let pd = if mdef == self.player_id {
            self.youmonst_data()
        } else {
            self.mdat(mdef)
        };
        let Some(pd) = pd else {
            return; // just in case
        };
        // AD_ACID and AD_ENCH are handled in passivemm() and passiveum()
        let (dmgtyp, chance) = if dmgtype(pd, Ad::Corrode) {
            (ErodeType::Corrode, 1)
        } else if dmgtype(pd, Ad::Rust) {
            (ErodeType::Rust, 1)
        } else if dmgtype(pd, Ad::Fire) && pd.id != Some(Pm::STEAM_VORTEX) {
            // steam vortex: fire resist applies, fire damage doesn't
            (ErodeType::Burn, 6)
        } else {
            return;
        };
        if self.rn2(chance) == 0 {
            self.erode_obj(obj, None, dmgtyp, EF_GREASE | EF_VERBOSE, events);
        }
    }
}

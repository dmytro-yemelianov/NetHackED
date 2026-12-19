//! The handlers of C's `mhitm_ad_*` of card H1 (uhitm.c). X1 wrote the stubs; H1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_types::Attack;

impl SimulationWorld {
    /// C `mhitm_ad_phys(magr, mattk, mdef, mhm)` (uhitm.c). Stub (H1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_phys
    pub fn mhitm_ad_phys(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_phys");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }
}

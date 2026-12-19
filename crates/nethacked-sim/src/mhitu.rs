//! The monsters' attacks on the hero that H1 ports (C mhitu.c). X1 wrote the seams; H1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_types::Attack;

impl SimulationWorld {
    /// C `could_seduce(magr, mdef, mattk)` (mhitu.c). Stub (H1): 0.
    // C: mhitu.c could_seduce
    pub fn could_seduce(&mut self, _magr: ActorId, _mdef: ActorId, _mattk: Option<&Attack>) -> i32 {
        self.entered_stub("could_seduce");
        0
    }

    /// C `explmu(mon, mattk, ufound)` (mhitu.c). Stub (H1): a miss.
    // C: mhitu.c explmu
    pub fn explmu(
        &mut self,
        _mon: ActorId,
        _mattk: &Attack,
        _ufound: bool,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("explmu");
        MAttk::MISS
    }
}

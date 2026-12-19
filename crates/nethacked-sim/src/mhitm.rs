//! The monsters' attacks on each other that H2 ports (C mhitm.c, explode.c `explmm`). X1 wrote the seams; H2 fills them.
//! H1 ports `failed_grab` and `rustm`, which `mhitu.c` calls too.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

mod grab;

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_types::Attack;

impl SimulationWorld {
    /// C `explmm(magr, mdef, mattk)` (explode.c). Stub (H2): a miss.
    // C: explode.c explmm
    pub fn explmm(
        &mut self,
        _magr: ActorId,
        _mdef: ActorId,
        _mattk: &Attack,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("explmm");
        MAttk::MISS
    }
}

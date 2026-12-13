//! A monster steps on a trap (C trap.c `mintrap`). X1 wrote the seam; M6 fills it.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::mon_types::MTrap;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mintrap(mon, mintrapflags)` (trap.c): `mon` is on its square's
    /// trap, if there is one. Stub (M6): not caught.
    // C: trap.c mintrap
    pub fn mintrap(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> MTrap {
        self.entered_stub("mintrap");
        MTrap::NotCaught
    }
}

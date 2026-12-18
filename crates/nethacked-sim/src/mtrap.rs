//! A monster steps on a trap (C trap.c `mintrap`). X1 wrote the seam; M6 fills it.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::mon_types::MTrap;
use crate::world::SimulationWorld;

/// C hack.h `mintrapflags`: what the caller of `mintrap` says of how the
/// monster came to the trap.
pub mod mintrapflags {
    /// C `NO_TRAP_FLAGS`.
    pub const NO_TRAP_FLAGS: u32 = 0x00;
    /// C `FORCETRAP`: triggering not left to chance.
    pub const FORCETRAP: u32 = 0x01;
    /// C `NOWEBMSG`: suppress the stumble into a web message.
    pub const NOWEBMSG: u32 = 0x02;
    /// C `FORCEBUNGLE`: adjustments appropriate for bungling.
    pub const FORCEBUNGLE: u32 = 0x04;
    /// C `RECURSIVETRAP`: the trap changed into another type this same turn.
    pub const RECURSIVETRAP: u32 = 0x08;
    /// C `TOOKPLUNGE`: used `>` to enter a pit below.
    pub const TOOKPLUNGE: u32 = 0x10;
}

impl SimulationWorld {
    /// C `mintrap(mon, mintrapflags)` (trap.c): `mon` is on its square's
    /// trap, if there is one; `mintrapflags` are [`mintrapflags`]. Stub (M6):
    /// not caught.
    // C: trap.c mintrap
    pub fn mintrap(
        &mut self,
        _mon: ActorId,
        _mintrapflags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> MTrap {
        self.entered_stub("mintrap");
        MTrap::NotCaught
    }
}

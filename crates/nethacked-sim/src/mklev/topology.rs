//! The stubs of card L1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until L1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mklev.c` `occupied` (card L1): a stub until its card replaces it.
    // C: mklev.c occupied
    pub fn occupied(&self, _at: Coord) -> bool {
        self.entered_stub("occupied");
        false
    }
}

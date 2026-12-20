//! The stubs of card R1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until R1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `hack.c` `findtravelpath` (card R1): a stub until its card replaces it.
    // C: hack.c findtravelpath
    pub fn findtravelpath(&mut self, _mode: i32) -> bool {
        self.entered_stub("findtravelpath");
        false
    }
}

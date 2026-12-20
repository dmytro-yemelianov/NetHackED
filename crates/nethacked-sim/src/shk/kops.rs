//! The stubs of card S1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until S1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `shk.c` `hot_pursuit` (card S1): a stub until its card replaces it.
    // C: shk.c hot_pursuit
    pub fn hot_pursuit(&mut self, _shkp: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("hot_pursuit");
    }
}

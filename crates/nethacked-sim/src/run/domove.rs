//! The stubs of card R1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until R1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The hero's step in `dir` (C reads `u.dx`, `u.dy`): the engine's `handle_move`, until R1.
    // C: hack.c domove
    pub fn domove(&mut self, dir: Direction) -> Vec<GameEvent> {
        self.entered_stub("domove");
        self.handle_move(dir)
    }
}

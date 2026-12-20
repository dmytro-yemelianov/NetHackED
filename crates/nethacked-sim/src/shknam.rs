//! The stubs of card L3 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until L3 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `shknam.c` `stock_room` (card L3): a stub until its card replaces it.
    // C: shknam.c stock_room
    pub fn stock_room(&mut self, _shp_indx: i32, _sroom: usize, _events: &mut Vec<GameEvent>) {
        self.entered_stub("stock_room");
    }
}

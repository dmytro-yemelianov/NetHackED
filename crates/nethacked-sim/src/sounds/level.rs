//! The stubs of card C1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until C1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `sounds.c` `dosounds` (card C1): a stub until its card replaces it.
    // C: sounds.c dosounds
    pub fn dosounds(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("dosounds");
    }

    /// C `mon.c` `get_iter_mons` (card C1): a stub until its card replaces it.
    // C: mon.c get_iter_mons
    pub fn get_iter_mons(&self, _bfunc: fn(&SimulationWorld, ActorId) -> bool) -> Option<ActorId> {
        self.entered_stub("get_iter_mons");
        None
    }
}

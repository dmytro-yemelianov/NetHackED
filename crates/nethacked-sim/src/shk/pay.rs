//! The stubs of card P1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until P1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `shk.c` `money2u` (card P1): a stub until its card replaces it.
    // C: shk.c money2u
    pub fn money2u(&mut self, _mon: ActorId, _amount: i64, _events: &mut Vec<GameEvent>) {
        self.entered_stub("money2u");
    }
}

impl SimulationWorld {
    /// `p`: pay the bill. The engine pays through `ActionAst::Pay`; P1 routes both here.
    // C: shk.c dopay
    pub fn dopay(&mut self) -> Vec<GameEvent> {
        self.entered_stub("dopay");
        Vec::new()
    }
}

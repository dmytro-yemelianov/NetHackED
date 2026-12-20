//! The stubs of card V1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until V1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `vault.c` `gd_move` (card V1): a stub until its card replaces it.
    // C: vault.c gd_move
    pub fn gd_move(&mut self, _grd: ActorId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("gd_move");
        0
    }

    /// C `vault.c` `grddead` (card V1): a stub until its card replaces it.
    // C: vault.c grddead
    pub fn grddead(&mut self, _grd: ActorId) -> bool {
        self.entered_stub("grddead");
        false
    }

    /// C `vault.c` `invault` (card V1): a stub until its card replaces it.
    // C: vault.c invault
    pub fn invault(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("invault");
    }

    /// C `vault.c` `paygd` (card V1): a stub until its card replaces it.
    // C: vault.c paygd
    pub fn paygd(&mut self, _silently: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("paygd");
    }

    /// C `vault.c` `uleftvault` (card V1): a stub until its card replaces it.
    // C: vault.c uleftvault
    pub fn uleftvault(&mut self, _grd: Option<ActorId>, _events: &mut Vec<GameEvent>) {
        self.entered_stub("uleftvault");
    }
}

//! The stubs of card R1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until R1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `hack.c` `avoid_running_into_trap_or_liquid` (card R1): a stub until its card replaces it.
    // C: hack.c avoid_running_into_trap_or_liquid
    pub fn avoid_running_into_trap_or_liquid(&mut self, _at: Coord) -> bool {
        self.entered_stub("avoid_running_into_trap_or_liquid");
        false
    }

    /// C `hack.c` `could_move_onto_boulder` (card R1): a stub until its card replaces it.
    // C: hack.c could_move_onto_boulder
    pub fn could_move_onto_boulder(&self, _at: Coord) -> bool {
        self.entered_stub("could_move_onto_boulder");
        false
    }

    /// C `hack.c` `crawl_destination` (card R1): a stub until its card replaces it.
    // C: hack.c crawl_destination
    pub fn crawl_destination(&self, _at: Coord) -> bool {
        self.entered_stub("crawl_destination");
        false
    }

    /// C `hack.c` `end_running` (card R1): a stub until its card replaces it.
    // C: hack.c end_running
    pub fn end_running(&mut self, _and_travel: bool) {
        self.entered_stub("end_running");
    }

    /// C `hack.c` `lookaround` (card R1): a stub until its card replaces it.
    // C: hack.c lookaround
    pub fn lookaround(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("lookaround");
    }

    /// C `cmd.c` `set_move_cmd` (card R1): a stub until its card replaces it.
    // C: cmd.c set_move_cmd
    pub fn set_move_cmd(&mut self, _dir: i32, _run: i32) {
        self.entered_stub("set_move_cmd");
    }

    /// C `hack.c` `u_rooted` (card R1): a stub until its card replaces it.
    // C: hack.c u_rooted
    pub fn u_rooted(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("u_rooted");
        false
    }
}

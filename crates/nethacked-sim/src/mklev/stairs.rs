//! The stubs of card L2 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until L2 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `dungeon.c` `Is_branchlev` (card L2): a stub until its card replaces it.
    // C: dungeon.c Is_branchlev
    #[allow(non_snake_case)]
    pub fn Is_branchlev(&self, _lev: DLevel) -> Option<BranchId> {
        self.entered_stub("Is_branchlev");
        None
    }

    /// C `mklev.c` `mkstairs` (card L2): a stub until its card replaces it.
    // C: mklev.c mkstairs
    pub fn mkstairs(&mut self, _at: Coord, _up: bool, _croom: usize, _force: bool) {
        self.entered_stub("mkstairs");
    }

    /// C `mklev.c` `place_branch` (card L2): a stub until its card replaces it.
    // C: mklev.c place_branch
    pub fn place_branch(&mut self, _br: Option<BranchId>, _at: Coord) {
        self.entered_stub("place_branch");
    }

    /// C `stairs.c` `stairway_add` (card L2): a stub until its card replaces it.
    // C: stairs.c stairway_add
    pub fn stairway_add(&mut self, _at: Coord, _up: bool, _isladder: bool, _dest: DLevel) {
        self.entered_stub("stairway_add");
    }

    /// C `stairs.c` `stairway_find` (card L2): a stub until its card replaces it.
    // C: stairs.c stairway_find
    pub fn stairway_find(&self, _fromdlev: DLevel) -> Option<Stairway> {
        self.entered_stub("stairway_find");
        None
    }

    /// C `stairs.c` `stairway_find_dir` (card L2): a stub until its card replaces it.
    // C: stairs.c stairway_find_dir
    pub fn stairway_find_dir(&self, _up: bool) -> Option<Stairway> {
        self.entered_stub("stairway_find_dir");
        None
    }

    /// C `stairs.c` `stairway_find_special_dir` (card L2): a stub until its card replaces it.
    // C: stairs.c stairway_find_special_dir
    pub fn stairway_find_special_dir(&self, _up: bool) -> Option<Stairway> {
        self.entered_stub("stairway_find_special_dir");
        None
    }

    /// C `stairs.c` `stairway_free_all` (card L2): a stub until its card replaces it.
    // C: stairs.c stairway_free_all
    pub fn stairway_free_all(&mut self) {
        self.entered_stub("stairway_free_all");
    }

    /// C `stairs.c` `u_on_dnstairs` (card L2): a stub until its card replaces it.
    // C: stairs.c u_on_dnstairs
    pub fn u_on_dnstairs(&mut self) {
        self.entered_stub("u_on_dnstairs");
    }

    /// C `stairs.c` `u_on_sstairs` (card L2): a stub until its card replaces it.
    // C: stairs.c u_on_sstairs
    pub fn u_on_sstairs(&mut self, _upflag: i32) {
        self.entered_stub("u_on_sstairs");
    }

    /// C `stairs.c` `u_on_upstairs` (card L2): a stub until its card replaces it.
    // C: stairs.c u_on_upstairs
    pub fn u_on_upstairs(&mut self) {
        self.entered_stub("u_on_upstairs");
    }
}

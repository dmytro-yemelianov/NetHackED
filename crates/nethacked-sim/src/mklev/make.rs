//! The stubs of card L2 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until L2 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mklev.c` `clear_level_structures` (card L2): a stub until its card replaces it.
    // C: mklev.c clear_level_structures
    pub fn clear_level_structures(&mut self) {
        self.entered_stub("clear_level_structures");
    }

    /// C `engrave.c` `make_engr_at` (card L2): a stub until its card replaces it.
    // C: engrave.c make_engr_at
    pub fn make_engr_at(
        &mut self,
        _at: Coord,
        _s: &str,
        _pristine_s: &str,
        _e_time: i64,
        _e_type: i32,
    ) {
        self.entered_stub("make_engr_at");
    }
}

impl SimulationWorld {
    /// The level geometry of a new level: the engine's generator, until L2 ports `makelevel`.
    /// C `newgame` (allmain.c:807) and `goto_level` (do.c:1699) call it.
    // C: mklev.c mklev
    pub fn mklev(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("mklev");
        self.level = nethacked_dungeon::generate_dungeon_level(&mut self.rng);
    }

    /// A random square of room `croom` (C `somexy`: two draws for a rectangle).
    // not modelled: an irregular room or a subroom (L2)
    // C: mkroom.c somexy
    pub fn somexy(&mut self, croom: usize) -> Option<Coord> {
        self.entered_stub("somexy");
        let room = self.level.rooms.get(croom).copied()?;
        // C's lx..hx is the floor; the engine's room has its walls
        let x = self.rn1((room.x2 - room.x1 - 1) as u32, room.x1 as i32 + 1);
        let y = self.rn1((room.y2 - room.y1 - 1) as u32, room.y1 as i32 + 1);
        Some(Coord::new_unchecked(x as usize, y as usize))
    }
}

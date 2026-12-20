//! The stubs of card L3 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until L3 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mkroom.c` `do_mkroom` (card L3): a stub until its card replaces it.
    // C: mkroom.c do_mkroom
    pub fn do_mkroom(&mut self, _roomtype: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("do_mkroom");
    }
}

impl SimulationWorld {
    /// The part of C's `fill_ordinary_room` the engine makes: the room's monster (mklev.c:973-979).
    /// `bonus_items` is C's second argument (the objects, L3).
    // not modelled: the web of a giant spider (mklev.c:976-978, M6)
    // C: mklev.c fill_ordinary_room
    pub fn fill_ordinary_room(
        &mut self,
        croom: usize,
        _bonus_items: bool,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("fill_ordinary_room");
        let Some(room) = self.level.rooms.get(croom).copied() else {
            return;
        };
        if room.room_type != nethacked_dungeon::RoomType::Normal {
            return;
        }
        if !self.hero_has_amulet() && self.rn2(3) != 0 {
            return;
        }
        if let Some(at) = self.somexyspace(&room) {
            self.makemon(None, Some(at), crate::mon_types::MmFlags::NOGRP, events);
        }
    }
}

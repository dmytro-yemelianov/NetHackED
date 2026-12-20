//! The stubs of card T1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until T1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `priest.c` `clearpriests` (card T1): a stub until its card replaces it.
    // C: priest.c clearpriests
    pub fn clearpriests(&mut self) {
        self.entered_stub("clearpriests");
    }

    /// C `priest.c` `forget_temple_entry` (card T1): a stub until its card replaces it.
    // C: priest.c forget_temple_entry
    pub fn forget_temple_entry(&mut self, _priest: ActorId) {
        self.entered_stub("forget_temple_entry");
    }

    /// C `priest.c` `ghod_hitsu` (card T1): a stub until its card replaces it.
    // C: priest.c ghod_hitsu
    pub fn ghod_hitsu(&mut self, _priest: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("ghod_hitsu");
    }

    /// C `priest.c` `intemple` (card T1): a stub until its card replaces it.
    // C: priest.c intemple
    pub fn intemple(&mut self, _roomno: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("intemple");
    }

    /// C `priest.c` `mk_roamer` (card T1): a stub until its card replaces it.
    // C: priest.c mk_roamer
    pub fn mk_roamer(
        &mut self,
        _ptr: usize,
        _alignment: i8,
        _at: Coord,
        _peaceful: bool,
        _events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        self.entered_stub("mk_roamer");
        None
    }

    /// C `priest.c` `pri_move` (card T1): a stub until its card replaces it.
    // C: priest.c pri_move
    pub fn pri_move(&mut self, _priest: ActorId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("pri_move");
        0
    }

    /// C `priest.c` `priest_talk` (card T1): a stub until its card replaces it.
    // C: priest.c priest_talk
    pub fn priest_talk(&mut self, _priest: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("priest_talk");
    }

    /// C `priest.c` `restpriest` (card T1): a stub until its card replaces it.
    // C: priest.c restpriest
    pub fn restpriest(&mut self, _mtmp: ActorId, _ghostly: bool) {
        self.entered_stub("restpriest");
    }
}

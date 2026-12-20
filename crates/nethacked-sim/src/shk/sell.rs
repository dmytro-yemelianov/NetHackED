//! The stubs of card P2 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until P2 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `shk.c` `donate_gold` (card P2): a stub until its card replaces it.
    // C: shk.c donate_gold
    pub fn donate_gold(
        &mut self,
        _gltmp: i64,
        _shkp: ActorId,
        _selling: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("donate_gold");
    }

    /// C `shk.c` `finish_paybill` (card P2): a stub until its card replaces it.
    // C: shk.c finish_paybill
    pub fn finish_paybill(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("finish_paybill");
    }

    /// C `shk.c` `paybill` (card P2): a stub until its card replaces it.
    // C: shk.c paybill
    pub fn paybill(
        &mut self,
        _croaked: i32,
        _silently: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("paybill");
        false
    }

    /// C `shk.c` `sellobj` (card P2): a stub until its card replaces it.
    // C: shk.c sellobj
    pub fn sellobj(&mut self, _obj: ItemId, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("sellobj");
    }

    /// C `shk.c` `sellobj_state` (card P2): a stub until its card replaces it.
    // C: shk.c sellobj_state
    pub fn sellobj_state(&mut self, _deliberate: i32) {
        self.entered_stub("sellobj_state");
    }

    /// C `shk.c` `shk_names_obj` (card P2): a stub until its card replaces it.
    // C: shk.c shk_names_obj
    pub fn shk_names_obj(
        &mut self,
        _shkp: ActorId,
        _obj: ItemId,
        _fmt: &str,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("shk_names_obj");
    }

    /// C `shk.c` `shkcatch` (card P2): a stub until its card replaces it.
    // C: shk.c shkcatch
    pub fn shkcatch(
        &mut self,
        _obj: ItemId,
        _at: Coord,
        _events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        self.entered_stub("shkcatch");
        None
    }
}

impl SimulationWorld {
    /// `I` with a bill: the count of the unpaid objects (`mode` 0), or the itemized list (1).
    // C: shk.c doinvbill
    pub fn doinvbill(&mut self, _mode: i32) -> i32 {
        self.entered_stub("doinvbill");
        0
    }
}

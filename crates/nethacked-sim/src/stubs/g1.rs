//! The stubs that card G1 of M7 ports (the plan's Stubs table).

use nethacked_arena::ItemId;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    // C: engrave.c:1645 del_engr
    // not ported: del_engr (G1)
    pub(crate) fn del_engr(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("del_engr");
    }

    // C: write.c:74 dowrite
    // not ported: dowrite (G1)
    pub(crate) fn dowrite(&mut self, _pen: ItemId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("dowrite");
        0
    }

    // C: engrave.c:1667 rloc_engr
    // not ported: rloc_engr (G1)
    pub(crate) fn rloc_engr(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("rloc_engr");
    }
}

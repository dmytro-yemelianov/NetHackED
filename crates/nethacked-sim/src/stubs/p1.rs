//! The stubs that card P1 of M7 ports (the plan's Stubs table).

use nethacked_arena::ItemId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    // C: artifact.c:526 confers_luck
    // not ported: confers_luck (P1)
    pub(crate) fn confers_luck(&self, _obj: ItemId) -> bool {
        self.entered_stub("confers_luck");
        false
    }

    // C: artifact.c:2821 get_artifact
    // not ported: get_artifact (P1)
    pub(crate) fn get_artifact(&self, _obj: ItemId) -> Option<usize> {
        self.entered_stub("get_artifact");
        None
    }

    // C: potion.c:461 make_glib
    // not ported: make_glib (P1)
    pub(crate) fn make_glib(&mut self, _xtime: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("make_glib");
    }

    // C: attrib.c:441 set_moreluck
    // not ported: set_moreluck (P1)
    pub(crate) fn set_moreluck(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("set_moreluck");
    }

    // C: artifact.c:516 spec_ability
    // not ported: spec_ability (P1)
    pub(crate) fn spec_ability(&self, _otmp: ItemId, _abil: u64) -> bool {
        self.entered_stub("spec_ability");
        false
    }

    // C: pray.c:161 stuck_in_wall
    // not ported: stuck_in_wall (P1)
    pub(crate) fn stuck_in_wall(&self) -> bool {
        self.entered_stub("stuck_in_wall");
        false
    }
}

//! The stubs that card C1 of M7 ports (the plan's Stubs table).

use nethacked_arena::ItemId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    // C: timeout.c:1193 learn_egg_type
    // not ported: learn_egg_type (C1)
    pub(crate) fn learn_egg_type(&mut self, _mnum: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("learn_egg_type");
    }

    // C: mkobj.c:1500 shrink_glob
    // not ported: shrink_glob (C1)
    pub(crate) fn shrink_glob(
        &mut self,
        _glob: ItemId,
        _expire_time: i64,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("shrink_glob");
    }

    // C: mkobj.c:1473 start_glob_timeout
    // not ported: start_glob_timeout (C1)
    pub(crate) fn start_glob_timeout(
        &mut self,
        _obj: ItemId,
        _when: i64,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("start_glob_timeout");
    }

    // C: polyself.c:2160 ugolemeffects
    // not ported: ugolemeffects (C1)
    pub(crate) fn ugolemeffects(&mut self, _damtype: i32, _dam: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("ugolemeffects");
    }
}

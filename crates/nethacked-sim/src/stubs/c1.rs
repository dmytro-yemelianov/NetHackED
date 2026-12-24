//! The stubs that card C1 of M7 ports (the plan's Stubs table).

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    // C: timeout.c:1193 learn_egg_type
    // not ported: learn_egg_type (C1)
    pub(crate) fn learn_egg_type(&mut self, _mnum: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("learn_egg_type");
    }
}

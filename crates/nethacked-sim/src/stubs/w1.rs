//! The stubs that card W1 of M7 ports (the plan's Stubs table).

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    // C: zap.c:6275 wish_history_menu
    // not ported: wish_history_menu (W1)
    pub(crate) fn wish_history_menu(&mut self, _buf: &mut String, _events: &mut Vec<GameEvent>) {
        self.entered_stub("wish_history_menu");
    }
}

//! C `questpgr.c`: the arrival message of a special level. C3's.

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    // C: questpgr.c deliver_splev_message
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn deliver_splev_message(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("deliver_splev_message");
    }
}

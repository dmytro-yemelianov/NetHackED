//! Wearing and taking off (C `do_wear.c`).

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// `W`: put on a suit of armor (today's dressing path).
    // C: do_wear.c dowear
    pub(crate) fn wear(&mut self, idx: usize) -> Vec<GameEvent> {
        self.handle_dressing(idx, true)
    }

    /// `T`: take off a worn suit of armor (today's dressing path).
    // C: do_wear.c dotakeoff
    pub(crate) fn take_off(&mut self, idx: usize) -> Vec<GameEvent> {
        self.handle_dressing(idx, false)
    }
}

//! Untrapping (trap.c), card T4.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

mod others;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `dountrap()`: `#untrap` toward `at`. True when it took time.
    // C: trap.c dountrap
    // not modelled: all of it (T4)
    pub(crate) fn dountrap(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("dountrap");
        false
    }
}

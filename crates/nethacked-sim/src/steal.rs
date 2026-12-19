//! A thief's gold and amulet (C steal.c). X1 wrote the seams; G1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;

impl SimulationWorld {
    /// C `stealgold(mon)` (steal.c). Stub (G1): nothing.
    // C: steal.c stealgold
    pub fn stealgold(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("stealgold");
    }

    /// C `stealamulet(mon)` (steal.c). Stub (G1): nothing.
    // C: steal.c stealamulet
    pub fn stealamulet(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("stealamulet");
    }

    /// C `thiefdead()` (steal.c). Stub (G1): nothing.
    // C: steal.c thiefdead
    pub fn thiefdead(&mut self) {
        self.entered_stub("thiefdead");
    }
}

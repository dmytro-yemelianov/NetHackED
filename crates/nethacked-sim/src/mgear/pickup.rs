//! What a monster picks up from the floor (G2; C mon.c).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mpickstuff(mon)` (mon.c): `mon` picks up what it likes where it
    /// stands. True when it did. Stub (G2): false.
    // C: mon.c mpickstuff
    pub fn mpickstuff(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("mpickstuff");
        false
    }
}

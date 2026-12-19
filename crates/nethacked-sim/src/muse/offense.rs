//! A monster's offensive items (C muse.c). X1 wrote the seams; U2 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;

impl SimulationWorld {
    /// C `find_offensive(mon)` (muse.c). Stub (U2): false.
    // C: muse.c find_offensive
    pub fn find_offensive(&mut self, _mon: ActorId) -> bool {
        self.entered_stub("find_offensive");
        false
    }

    /// C `use_offensive(mon)` (muse.c). Stub (U2): 0.
    // C: muse.c use_offensive
    pub fn use_offensive(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("use_offensive");
        0
    }
}

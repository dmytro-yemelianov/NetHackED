//! Waking and hiding (V2; C mon.c `wakeup`, `hideunder`, `maybe_unhide_at`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `wakeup(mon, via_attack)` (mon.c): `mon` wakes, and is angry when it
    /// was attacked. Stub (V2): today's anger.
    // C: mon.c wakeup
    pub fn wakeup(&mut self, mon: ActorId, via_attack: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("wakeup");
        if via_attack {
            if let Some(m) = self.arena.actors.get_mut(mon) {
                m.is_peaceful = false;
            }
        }
    }

    /// C `hideunder(mon)` (mon.c): `mon` hides under an object or in the
    /// ceiling. True when it did. Stub (V2): false.
    // C: mon.c hideunder
    pub fn hideunder(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("hideunder");
        false
    }

    /// C `maybe_unhide_at(x, y)` (mon.c): a hider at `c` shows itself if its
    /// hiding place is gone. Stub (V2): nothing.
    // C: mon.c maybe_unhide_at
    pub fn maybe_unhide_at(&mut self, _c: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("maybe_unhide_at");
    }
}

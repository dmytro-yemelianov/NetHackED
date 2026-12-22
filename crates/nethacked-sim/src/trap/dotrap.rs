//! What a trap does when walked into (trap.c), card T1.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::mon_types::MTrap;
use crate::world::SimulationWorld;
use nethacked_arena::{ActorId, ItemId};
use nethacked_types::Coord;

impl SimulationWorld {
    /// C `dotrap`.
    // C: trap.c dotrap
    // not modelled: all of it (T1)
    pub(crate) fn dotrap(&mut self, trap: Coord, _trflags: u32, events: &mut Vec<GameEvent>) {
        self.entered_stub("dotrap");
        events.extend(self.spring_trap_on_hero(trap));
    }

    /// C `mintrap(mon, mintrapflags)` (trap.c): `mon` is on its square's
    /// trap, if there is one; `mintrapflags` are [`mintrapflags`]. Stub:
    /// not caught.
    // C: trap.c mintrap
    // not modelled: all of it (T1)
    pub fn mintrap(
        &mut self,
        _mon: ActorId,
        _mintrapflags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> MTrap {
        self.entered_stub("mintrap");
        MTrap::NotCaught
    }

    /// C `steedintrap`.
    // C: trap.c steedintrap
    // not modelled: all of it (T1)
    pub(crate) fn steedintrap(
        &mut self,
        _trap: Coord,
        _obj: Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("steedintrap");
        0
    }
}

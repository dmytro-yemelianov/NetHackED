//! Sitting and laying eggs, card F2.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `egg_type_from_parent`.
    // C: mon.c egg_type_from_parent
    // not modelled: all of it (F2)
    pub(crate) fn egg_type_from_parent(&self, _mnum: i32, _force_ordinary: bool) -> i32 {
        self.entered_stub("egg_type_from_parent");
        _mnum
    }

    /// C `dosit`.
    // C: sit.c dosit
    // not modelled: all of it (F2)
    pub(crate) fn dosit(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("dosit");
        false
    }
}

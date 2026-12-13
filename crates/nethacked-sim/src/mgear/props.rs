//! The properties a monster's gear or a spell gives it (G1; C worn.c, mon.c).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::{ActorId, ItemId};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mon_set_minvis(mon, cursed_potion)` (worn.c): `mon` is invisible,
    /// for good. Stub (G1): nothing.
    // C: worn.c mon_set_minvis
    pub fn mon_set_minvis(&mut self, _mon: ActorId, _cursed_potion: bool) {
        self.entered_stub("mon_set_minvis");
    }

    /// C `mon_adjust_speed(mon, adjust, obj)` (worn.c): `mon` is faster
    /// (`adjust` > 0), slower (< 0) or back at its speed (0) by `obj`. Stub (G1): nothing.
    // C: worn.c mon_adjust_speed
    pub fn mon_adjust_speed(
        &mut self,
        _mon: ActorId,
        _adjust: i32,
        _obj: Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mon_adjust_speed");
    }
}

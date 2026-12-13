//! Saddling a monster (G3; C steed.c).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::{ActorId, ItemId};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `can_saddle(mon)` (steed.c): whether `mon` can carry a saddle.
    /// Stub (G3): never.
    // C: steed.c can_saddle
    pub fn can_saddle(&self, _mon: ActorId) -> bool {
        self.entered_stub("can_saddle");
        false
    }

    /// C `put_saddle_on_mon(saddle, mon)` (steed.c): `mon` wears `saddle`
    /// (a new one when `None`). Stub (G3): nothing.
    // C: steed.c put_saddle_on_mon
    pub fn put_saddle_on_mon(
        &mut self,
        _saddle: Option<ItemId>,
        _mon: ActorId,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("put_saddle_on_mon");
    }
}

//! A monster's armor (G1; C worn.c).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::WornMask;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `which_armor(mon, flag)` (worn.c): the object `mon` wears in the
    /// slot `flag`, which `mon.worn` and the `owornmask` of its pack tell.
    /// Stub (G1): none.
    // C: worn.c which_armor
    pub fn which_armor(&self, _mon: ActorId, _flag: WornMask) -> Option<ItemId> {
        self.entered_stub("which_armor");
        None
    }

    /// C `m_dowear(mon, creation)` (worn.c): `mon` puts on the armor it
    /// carries; `creation` makes it instant and silent. Stub (G1): nothing.
    // C: worn.c m_dowear
    pub fn m_dowear(&mut self, _mon: ActorId, _creation: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("m_dowear");
    }
}

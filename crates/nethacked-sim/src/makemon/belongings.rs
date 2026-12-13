//! What a monster carries (C3; C makemon.c `m_initinv`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `m_initinv(mon)` (makemon.c): the armor, tools and gold of a new
    /// monster, by class and species. Stub (C3): nothing.
    // C: makemon.c m_initinv
    pub fn m_initinv(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("m_initinv");
    }
}

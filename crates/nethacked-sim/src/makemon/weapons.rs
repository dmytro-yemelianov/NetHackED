//! What a monster is armed with (C3; C makemon.c `m_initweap`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `m_initweap(mon)` (makemon.c): the weapons of a new monster, by
    /// class and species. Stub (C3): nothing.
    // C: makemon.c m_initweap
    pub fn m_initweap(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("m_initweap");
    }
}

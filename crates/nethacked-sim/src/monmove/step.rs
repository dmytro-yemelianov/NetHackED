//! The monster's step (W2; C monmove.c `m_move`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::mon_types::MMove;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `m_move(mon, after)` (monmove.c): `mon` takes its step. Stub (W2):
    /// it stays (`MMOVE_NOTHING`); the present turn code moves monsters.
    // C: monmove.c m_move
    pub fn m_move(&mut self, _mon: ActorId, _after: bool, _events: &mut Vec<GameEvent>) -> MMove {
        self.entered_stub("m_move");
        MMove::Nothing
    }
}

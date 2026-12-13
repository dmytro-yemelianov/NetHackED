//! A pet's turn (P2; C dogmove.c `dog_move`, `finish_meating`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::mon_types::MMove;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `dog_move(mon, after)` (dogmove.c): a pet's step. Stub (P2): it
    /// stays (`MMOVE_NOTHING`).
    // C: dogmove.c dog_move
    pub fn dog_move(&mut self, _mon: ActorId, _after: bool, _events: &mut Vec<GameEvent>) -> MMove {
        self.entered_stub("dog_move");
        MMove::Nothing
    }

    /// C `finish_meating(mon)` (dogmove.c): `mon` is done eating. Stub (P2):
    /// clears `meating`.
    // C: dogmove.c finish_meating
    pub fn finish_meating(&mut self, mon: ActorId) {
        self.entered_stub("finish_meating");
        if let Some(m) = self.arena.actors.get_mut(mon) {
            m.mon.meating = 0;
        }
    }
}

//! A monster's gaze at the hero (mhitu.c `gazemu`), a seam X1 wrote for E1.
//! H1 ported `mattacku` (`mhitu/mattacku.rs`), H2 `mattackm`
//! (`mhitm/attack.rs`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;
use nethacked_types::Attack;

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `gazemu(mon, mattk)` (mhitu.c): `mon` gazes at the hero; the
    /// `M_ATTK_*` bits say what happened. Stub (M5b): a miss.
    // C: mhitu.c gazemu
    pub fn gazemu(
        &mut self,
        _mon: ActorId,
        _mattk: &Attack,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("gazemu");
        MAttk::MISS
    }
}

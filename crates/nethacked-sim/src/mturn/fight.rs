//! Monsters against monsters (P3; C mhitm.c `mdisplacem`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mdisplacem(attacker, defender, quietly)` (mhitm.c): `attacker`
    /// pushes `defender` aside and takes its square. Stub (P3): a miss;
    /// until gate 3 nobody is pushed aside.
    // C: mhitm.c mdisplacem
    pub fn mdisplacem(
        &mut self,
        _attacker: ActorId,
        _defender: ActorId,
        _quietly: bool,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("mdisplacem");
        MAttk::MISS
    }
}

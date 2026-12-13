//! The traps a monster knows (W1; C trap.c `mon_learns_traps`).

use nethacked_arena::ActorId;
use nethacked_types::TrapType;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mon_learns_traps(mon, ttyp)` (trap.c): `mon` knows traps of this
    /// type from now on (`mtrapseen`). Stub (W1): nothing.
    // C: trap.c mon_learns_traps
    pub fn mon_learns_traps(&mut self, _mon: ActorId, _ttyp: TrapType) {
        self.entered_stub("mon_learns_traps");
    }
}

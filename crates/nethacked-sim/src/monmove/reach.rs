//! The squares a monster may enter (W1; C mon.c `mfndpos`, `mon_allowflags`).

use nethacked_arena::ActorId;

use crate::mon_types::MonSquare;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mfndpos(mon, data, flag)` (mon.c:2207): the squares `mon` may step
    /// to, in C's order, each with its `info` bits. Stub (W1): none.
    // C: mon.c mfndpos
    pub fn mfndpos(&mut self, _mon: ActorId, _flag: u32) -> Vec<MonSquare> {
        self.entered_stub("mfndpos");
        Vec::new()
    }

    /// C `mon_allowflags(mon)` (mon.c): the `ALLOW_*` and door bits `mon` has.
    /// Stub (W1): none.
    // C: mon.c mon_allowflags
    pub fn mon_allowflags(&self, _mon: ActorId) -> u32 {
        self.entered_stub("mon_allowflags");
        0
    }
}

//! A monster uses an item (C muse.c). X1 wrote the seams; M5b fills them.

use nethacked_arena::ActorId;

mod defensive;
mod misc;
mod offense;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `find_defensive(mon, tryescape)` (muse.c): `mon` looks for an item
    /// or a stair to save itself. True when it found one. Stub (M5b): false.
    // C: muse.c find_defensive
    pub fn find_defensive(&mut self, _mon: ActorId, _tryescape: bool) -> bool {
        self.entered_stub("find_defensive");
        false
    }

    /// C `find_misc(mon)` (muse.c): `mon` looks for an item of other use.
    /// True when it found one. Stub (M5b): false.
    // C: muse.c find_misc
    pub fn find_misc(&mut self, _mon: ActorId) -> bool {
        self.entered_stub("find_misc");
        false
    }
}

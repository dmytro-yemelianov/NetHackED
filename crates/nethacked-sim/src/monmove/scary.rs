//! What a monster fears (W1; C monmove.c `onscary`).

use nethacked_arena::ActorId;
use nethacked_types::Coord;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `onscary(x, y, mon)` (monmove.c): the square scares `mon` (a scroll
    /// of scare monster, Elbereth, a sanctuary). Stub (W1): never.
    // C: monmove.c onscary
    pub fn onscary(&self, _c: Coord, _mon: ActorId) -> bool {
        self.entered_stub("onscary");
        false
    }
}

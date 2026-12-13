//! Where a monster thinks the hero is (W2; C monmove.c `set_apparxy`).

use nethacked_arena::ActorId;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `set_apparxy(mon)` (monmove.c:2211): `mux`, `muy` of `mon`. Stub
    /// (W2): the hero's square, with no draw.
    // C: monmove.c set_apparxy
    pub fn set_apparxy(&mut self, mon: ActorId) {
        self.entered_stub("set_apparxy");
        let here = self.hero_coord();
        if let Some(m) = self.arena.actors.get_mut(mon) {
            (m.mon.mux, m.mon.muy) = (here.x as i16, here.y as i16);
        }
    }
}

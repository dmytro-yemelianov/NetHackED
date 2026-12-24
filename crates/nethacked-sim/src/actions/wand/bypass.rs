//! The things that a zap passes by (worn.c `bypass_obj`, `clear_bypasses`).

use nethacked_arena::ItemId;
use nethacked_data::MonsterSpeciesId as M;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(clippy::ptr_arg)] // one shape for every port of the C zap
impl SimulationWorld {
    /// C `bypass_obj(obj)`: the zap under way does nothing to `obj`.
    // C: worn.c bypass_obj
    pub(crate) fn bypass_obj(&mut self, obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.arena.items[obj].obj.bypass = true;
        self.zapping.bypasses = true;
    }

    /// C `clear_bypasses()`: the zap is over; nothing is passed by, and a
    /// long worm that it made may change again.
    // C: worn.c clear_bypasses
    pub(crate) fn clear_bypasses(&mut self, _events: &mut Vec<GameEvent>) {
        for (_, item) in self.arena.items.iter_mut() {
            item.obj.bypass = false;
        }
        let worm = Some(i32::from(M::LONG_WORM.0));
        for mon in self.fmon() {
            let long = self.mdat(mon).is_some_and(|d| d.id == Some(M::LONG_WORM));
            let m = &mut self.arena.actors[mon];
            if long && !m.is_dead && m.mon.mcorpsenm == worm {
                m.mon.mcorpsenm = None;
            }
        }
        self.zapping.bypasses = false;
    }
}

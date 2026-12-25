//! What a stopped timer leaves behind: C's cleanup functions of timeout.c.

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId;

use super::{ObjectTimer, ObjectTimerKind, ObjectTimerTarget};
use crate::SimulationWorld;

impl SimulationWorld {
    /// The cleanup of a stopped timer's kind; only a burning object has one.
    pub(super) fn cleanup_timer(&mut self, timer: &ObjectTimer) {
        if timer.kind == ObjectTimerKind::BurnObject {
            self.cleanup_burn(timer.target, timer.due);
        }
    }

    /// C `end_burn(obj, timer_attached)`: a lit object goes out. A magic lamp
    /// and an artifact that shines have no timer.
    // C: timeout.c end_burn
    pub(crate) fn end_burn(&mut self, obj: ItemId, timer_attached: bool) {
        if !self.arena.items[obj].obj.lamplit {
            return; // C impossible: not lit
        }
        let magic = self.otyp(obj) == Some(ItemKindId::MAGIC_LAMP) || self.artifact_light(obj);
        if timer_attached && !magic {
            let target = ObjectTimerTarget::Active(obj);
            self.stop_object_timer(target, ObjectTimerKind::BurnObject);
        }
        // the engine lights some objects without a timer
        self.arena.items[obj].obj.lamplit = false;
        self.vision.full_recalc = true;
    }

    /// The light goes out and the unused fuel goes back to the object. The
    /// engine has no list of light sources: sight finds them by `lamplit`,
    /// so C's `del_light_source` is a new look at the level.
    // C: timeout.c cleanup_burn
    fn cleanup_burn(&mut self, target: ObjectTimerTarget, expire: u64) {
        let ObjectTimerTarget::Active(id) = target else {
            return;
        };
        let now = self.scheduler.turn;
        let Some(item) = self.arena.items.get_mut(id) else {
            return;
        };
        if !item.obj.lamplit {
            return; // C impossible: not lit
        }
        item.obj.age += expire as i64 - now as i64;
        item.obj.lamplit = false;
        self.vision.full_recalc = true;
    }
}

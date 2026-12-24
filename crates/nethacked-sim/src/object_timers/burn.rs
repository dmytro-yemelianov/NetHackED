//! What a stopped timer leaves behind: C's cleanup functions of timeout.c.

use super::{ObjectTimer, ObjectTimerKind, ObjectTimerTarget};
use crate::SimulationWorld;

impl SimulationWorld {
    /// The cleanup of a stopped timer's kind; only a burning object has one.
    pub(super) fn cleanup_timer(&mut self, timer: &ObjectTimer) {
        if timer.kind == ObjectTimerKind::BurnObject {
            self.cleanup_burn(timer.target, timer.due);
        }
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

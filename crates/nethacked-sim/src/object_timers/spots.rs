//! C's names for the queue's timers (timeout.c), of an object and of a
//! square, card H0. `start_timer` is
//! [`SimulationWorld::start_object_timer`], `stop_timer`
//! [`SimulationWorld::stop_object_timer`], `obj_stop_timers`
//! [`SimulationWorld::cancel_object_timers`].

use nethacked_arena::ItemId;
use nethacked_types::Coord;

use super::{ObjectTimerKind, ObjectTimerTarget};
use crate::SimulationWorld;

impl SimulationWorld {
    /// C `peek_timer(type, arg)`: the turn on which the timer runs out, 0 for
    /// none.
    // C: timeout.c peek_timer
    pub(crate) fn peek_timer(&self, kind: ObjectTimerKind, target: ObjectTimerTarget) -> u64 {
        let mut timers = self.object_timers.entries.iter();
        timers
            .find(|t| t.kind == kind && t.target == target)
            .map_or(0, |t| t.due)
    }

    /// C `obj_has_timer(object, timer_type)`.
    // C: timeout.c obj_has_timer
    pub(crate) fn obj_has_timer(&self, object: ItemId, kind: ObjectTimerKind) -> bool {
        self.peek_timer(kind, ObjectTimerTarget::Active(object)) != 0
    }

    /// C `obj_move_timers(src, dest)`: the timers of `src` are `dest`'s now.
    // C: timeout.c obj_move_timers
    #[allow(dead_code)] // the callers are M7's
    pub(crate) fn obj_move_timers(&mut self, src: ItemId, dest: ItemId) {
        for timer in &mut self.object_timers.entries {
            if timer.target == ObjectTimerTarget::Active(src) {
                timer.target = ObjectTimerTarget::Active(dest);
            }
        }
    }

    /// C `spot_stop_timers(x, y, func_index)`: the square has no timer of
    /// this kind any more.
    // C: timeout.c spot_stop_timers
    pub(crate) fn spot_stop_timers(&mut self, at: Coord, kind: ObjectTimerKind) {
        let spot = ObjectTimerTarget::Spot(at);
        let timers = &mut self.object_timers.entries;
        timers.retain(|t| t.target != spot || t.kind != kind);
    }

    /// C `spot_time_left(x, y, func_index)`: the turns until the square's
    /// timer runs out, 0 for none.
    // C: timeout.c spot_time_left
    pub(crate) fn spot_time_left(&self, at: Coord, kind: ObjectTimerKind) -> i64 {
        match self.peek_timer(kind, ObjectTimerTarget::Spot(at)) {
            0 => 0,
            expires => expires as i64 - self.scheduler.turn as i64,
        }
    }
}

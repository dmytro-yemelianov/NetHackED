//! What a stopped timer leaves behind: C's cleanup functions of timeout.c.

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;

use super::{ObjectTimer, ObjectTimerKind, ObjectTimerTarget};
use crate::{GameEvent, SimulationWorld};

impl SimulationWorld {
    /// The cleanup of a stopped timer's kind; only a burning object has one.
    pub(super) fn cleanup_timer(&mut self, timer: &ObjectTimer) {
        if timer.kind == ObjectTimerKind::BurnObject {
            self.cleanup_burn(timer.target, timer.due);
        }
    }

    /// C `begin_burn(obj, already_lit)`: it burns until the next of its magic
    /// times, and `age` is the fuel left once the timer has run out. A magic
    /// lamp and an artifact that shines burn no fuel. There had better not be
    /// a burn already running on the object. Sight finds a lit object by
    /// `lamplit`, so C's `new_light_source` is a new look at the level.
    // C: timeout.c begin_burn
    #[allow(clippy::ptr_arg)] // the events of its callers' table
    pub(crate) fn begin_burn(
        &mut self,
        obj: ItemId,
        already_lit: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        let magic = self.otyp(obj) == Some(K::MAGIC_LAMP) || self.artifact_light(obj);
        let item = &self.arena.items[obj];
        let age = item.obj.age;
        if age == 0 && !magic {
            return;
        }
        let after = |times: &[i64]| age - times.iter().find(|t| age > **t).copied().unwrap_or(0);
        let turns = match self.otyp(obj) {
            _ if magic => 0,
            Some(K::POT_OIL) if item.obj.odiluted => (3 * age + 2) / 4,
            Some(K::BRASS_LANTERN | K::OIL_LAMP) => after(&[150, 100, 50, 25]),
            Some(K::CANDELABRUM_OF_INVOCATION | K::TALLOW_CANDLE | K::WAX_CANDLE) => {
                after(&[75, 15])
            }
            _ => age, // a potion of oil; C impossible: unexpected
        };
        let target = ObjectTimerTarget::Active(obj);
        let kind = ObjectTimerKind::BurnObject;
        let lit = magic || self.start_object_timer_signed(target, kind, turns).is_ok();
        let obj = &mut self.arena.items[obj].obj;
        obj.lamplit = lit;
        if lit {
            obj.age -= turns;
        }
        if !already_lit {
            self.vision.full_recalc = true;
        }
    }

    /// C `end_burn(obj, timer_attached)`: a lit object goes out. A magic lamp
    /// and an artifact that shines have no timer.
    // C: timeout.c end_burn
    pub(crate) fn end_burn(&mut self, obj: ItemId, timer_attached: bool) {
        if !self.arena.items[obj].obj.lamplit {
            return; // C impossible: not lit
        }
        let magic = self.otyp(obj) == Some(K::MAGIC_LAMP) || self.artifact_light(obj);
        if timer_attached && !magic {
            // cleanup_burn darkens it and gives the fuel back
            let target = ObjectTimerTarget::Active(obj);
            self.stop_object_timer(target, ObjectTimerKind::BurnObject);
            return;
        }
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

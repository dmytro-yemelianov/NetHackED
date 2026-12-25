//! Splitting a stack (C `mkobj.c splitobj`), for a counted command and for
//! each missile of a volley, and undoing the split (`unsplitobj`).

use nethacked_arena::ItemId;

use crate::events::GameEvent;
use crate::object_timers::ObjectTimerTarget;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `splitobj(obj, num)`: `num` of the stack `obj` become a new object
    /// in the same place, with no worn slot; the rest stays `obj`. The part
    /// keeps the stack's letter until it is put in the pack anew. The new
    /// object's `o_id` comes from `nextoid` (one draw).
    ///
    /// # Panics
    ///
    /// As C's `panic("splitobj")`: `obj` is missing, or `num` is 0 or not
    /// less than its count.
    // C: mkobj.c splitobj
    pub fn splitobj(&mut self, obj: ItemId, num: u32) -> ItemId {
        let mut otmp = self.arena.items[obj].clone();
        let quan = otmp.quantity;
        assert!(num > 0 && quan > num, "splitobj [num={num} quan={quan}]");
        let dear = self.oid_price_adjustment(&otmp, otmp.obj.o_id);
        otmp.obj.o_id = self.nextoid(dear, &otmp);
        otmp.quantity = num;
        otmp.obj.pickup_prev = false;
        // C owornmask = 0 (mkobj.c:472): the engine's slots name `obj`, not the copy
        otmp.obj.owornmask = 0;
        otmp.obj.lamplit = false; // ditto; obj_split_light_source sets it again
        let otmp = self.arena.spawn_item(otmp);
        self.arena.items[obj].quantity -= num;
        self.set_own_weight(obj);
        self.set_own_weight(otmp);
        if self.arena.items[obj].obj.unpaid {
            self.splitbill(obj, otmp);
        }
        if self.obj_sheds_light(obj) {
            self.obj_split_light_source(obj, otmp);
        }
        self.obj_split_timers(obj, otmp);
        otmp
    }

    /// C `obj_split_timers(src, dest)`: the part has the stack's timers.
    // C: timeout.c obj_split_timers
    fn obj_split_timers(&mut self, src: ItemId, dest: ItemId) {
        let of_src =
            |t: &&crate::object_timers::ObjectTimer| t.target == ObjectTimerTarget::Active(src);
        let timers = self.object_timers.entries().iter().filter(of_src);
        let timers: Vec<_> = timers.copied().collect();
        for timer in timers {
            let target = ObjectTimerTarget::Active(dest);
            // a new object has no timer of this kind, so it cannot fail
            let _ = self.start_object_timer_at(target, timer.kind, Some(timer.due));
        }
    }

    /// C `unsplitobj(obj)`: the part split off (`child`) goes back into the
    /// stack it came from, if they still merge. Its `o_id` draw stays drawn,
    /// as in C, which finds the two by `context.objsplit`. Whether they did.
    // C: mkobj.c unsplitobj
    pub(crate) fn unsplitobj(
        &mut self,
        child: ItemId,
        parent: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.merged_split(parent, child, events)
    }
}

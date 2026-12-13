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
    pub(crate) fn splitobj(&mut self, obj: ItemId, num: u32) -> ItemId {
        let mut otmp = self.arena.items[obj].clone();
        let quan = otmp.quantity;
        assert!(num > 0 && quan > num, "splitobj [num={num} quan={quan}]");
        otmp.obj.o_id = self.nextoid(obj, &otmp);
        otmp.quantity = num;
        otmp.obj.pickup_prev = false;
        // C owornmask = 0 (mkobj.c:472): the engine's slots name `obj`, not the copy
        otmp.obj.owornmask = 0;
        // lamplit stays as it is: C clears it and obj_split_light_source sets it again
        let otmp = self.arena.spawn_item(otmp);
        self.arena.items[obj].quantity -= num;
        self.set_own_weight(obj);
        self.set_own_weight(otmp);
        self.splitbill(obj, otmp);
        self.obj_split_timers(obj, otmp);
        otmp
    }

    /// C `splitbill(obj, otmp)`: the part takes its share of the stack's
    /// price, since the ledger holds the price of a whole object.
    // C: shk.c splitbill
    fn splitbill(&mut self, obj: ItemId, otmp: ItemId) {
        let part = u64::from(self.arena.items[otmp].quantity);
        let quan = part + u64::from(self.arena.items[obj].quantity);
        let Some(bill) = self.unpaid_items.iter_mut().find(|(i, _)| *i == obj) else {
            return;
        };
        let share = (u64::from(bill.1) * part / quan) as u32;
        bill.1 -= share;
        self.unpaid_items.push((otmp, share));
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
        self.merged(parent, child, events)
    }
}

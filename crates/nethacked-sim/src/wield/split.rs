//! Splitting a stack (C `mkobj.c splitobj`), for a counted wield or quiver
//! and for each missile of a volley.

use nethacked_arena::ItemId;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `splitobj(obj, num)`: `num` of the stack `obj` become a new object
    /// in the same place, with no worn slot; the rest stays `obj`. The new
    /// object's C `o_id` draws `rnd(2)` (`nextoid` -> `next_ident`,
    /// mkobj.c:521); the engine's id is its arena slot. Not modelled:
    /// `splitbill` for an unpaid stack (M5), `obj_split_timers` and
    /// `obj_split_light_source` (no weapon has either).
    ///
    /// # Panics
    ///
    /// As C's `panic("splitobj")`: `obj` is missing, or `num` is 0 or not
    /// less than its count.
    // C: mkobj.c splitobj
    pub(crate) fn splitobj(&mut self, obj: ItemId, num: u32) -> ItemId {
        let item = self
            .arena
            .items
            .get(obj)
            .expect("splitobj: no object")
            .clone();
        assert!(
            num > 0 && item.quantity > num,
            "splitobj [num={num} quan={}]",
            item.quantity
        );
        let mut otmp = item;
        // C nextoid: one next_ident(), oid_price_adjustment draws nothing
        let _ident = self.rnd(2);
        let unit = otmp.weight / otmp.quantity;
        otmp.quantity = num;
        otmp.weight = unit * num;
        let parent = &mut self.arena.items[obj];
        parent.quantity -= num;
        parent.weight -= otmp.weight;
        // owornmask = 0: the engine's slots name `obj`, not the copy
        self.arena.spawn_item(otmp)
    }
}

//! What a monster can carry, touch and reach (W1; C mon.c `can_carry`,
//! `can_touch_safely`, `could_reach_item`, `cursed_object_at`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_types::Coord;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `can_carry(mon, item)` (mon.c:1990): how many of the stack `mon`
    /// can lift, 0 for none. Stub (W1): the whole stack.
    // C: mon.c can_carry
    pub fn can_carry(&self, _mon: ActorId, item: ItemId) -> i32 {
        self.entered_stub("can_carry");
        i32::try_from(self.arena.items[item].quantity).unwrap_or(i32::MAX)
    }

    /// C `can_touch_safely(mon, item)` (mon.c): a cockatrice corpse, a
    /// silver object for a demon. Stub (W1): always.
    // C: mon.c can_touch_safely
    pub fn can_touch_safely(&self, _mon: ActorId, _item: ItemId) -> bool {
        self.entered_stub("can_touch_safely");
        true
    }

    /// C `could_reach_item(mon, x, y)` (dogmove.c): `mon` can get at the
    /// objects at `c` (not in a pit it cannot leave). Stub (W1): always.
    // C: dogmove.c could_reach_item
    pub fn could_reach_item(&self, _mon: ActorId, _c: Coord) -> bool {
        self.entered_stub("could_reach_item");
        true
    }

    /// C `cursed_object_at(x, y)` (dogmove.c): a cursed object lies at `c`.
    /// Stub (W1): never.
    // C: dogmove.c cursed_object_at
    pub fn cursed_object_at(&self, _c: Coord) -> bool {
        self.entered_stub("cursed_object_at");
        false
    }
}

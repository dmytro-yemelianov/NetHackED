//! What a monster goes for (W2; C monmove.c `mon_would_take_item`).

use nethacked_arena::{ActorId, ItemId};

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mon_would_take_item(mon, item)` (monmove.c): `mon` wants `item`
    /// (gold, gems, what it eats or wears). Stub (W2): always.
    // C: monmove.c mon_would_take_item
    pub fn mon_would_take_item(&self, _mon: ActorId, _item: ItemId) -> bool {
        self.entered_stub("mon_would_take_item");
        true
    }
}

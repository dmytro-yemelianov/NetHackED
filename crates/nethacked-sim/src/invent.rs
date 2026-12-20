//! The hero's inventory (invent.c): the order of the list (M4, card X2), the
//! letters (`letters`), merging (`merge`), taking in and giving out (`hold`),
//! the list (`show`), the order of a menu (`sortloot`), `#adjust` (`adjust`)
//! and the hero's gold (`purse`).

mod adjust;
pub(crate) mod here;
pub(crate) mod hold;
pub(crate) mod letters;
mod merge;
mod purse;
mod show;
mod sortloot;

pub use adjust::{compactify, AdjustSlot, SplitAmount};
pub use letters::INVLET_BASIC;
pub use show::{invletter_value, InvRow, InvView};
pub use sortloot::SortLoot;

use nethacked_arena::{sort_invent, ItemId};
use nethacked_data::ItemKindId;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `gi.invent`: the hero's objects in C's order, a stable sort by the
    /// letter's code with bit 040 flipped (`reorder_invent`, invent.c:739). An
    /// object with no letter keeps its arena order, behind the others. An
    /// action's item index is an index into this list.
    // C: invent.c reorder_invent
    pub fn invent(&self) -> Vec<ItemId> {
        let mut ids = self.arena.items_carried_by(self.player_id);
        sort_invent(&self.arena.items, &mut ids);
        ids
    }

    /// C `carrying(type)`: the first object of `otyp` in the hero's pack,
    /// not inside a container.
    // C: invent.c carrying
    pub(crate) fn carrying(&self, otyp: ItemKindId) -> Option<ItemId> {
        self.invent()
            .into_iter()
            .find(|&o| self.otyp(o) == Some(otyp))
    }
}

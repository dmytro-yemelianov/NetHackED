//! Calling and naming (do_name.c; cards K2, D2).

use nethacked_arena::ItemId;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `trycall(obj)` (do_name.c): offers to call the type of an object the
    /// hero used but could not tell. K2 calls it; D2 fills it.
    #[allow(dead_code)]
    pub(crate) fn trycall(&mut self, _id: ItemId) {
        // the rule is D2's
    }
}

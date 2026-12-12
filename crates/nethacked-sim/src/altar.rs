//! The altar (do.c `doaltarobj`; cards K1, D3).

use nethacked_arena::ItemId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `doaltarobj(obj)` (do.c:363): the flash of an object that lands on an
    /// altar, and the B/U/C it shows. K1 calls it when an object lands; D3
    /// fills it.
    #[allow(dead_code, clippy::ptr_arg)] // D3 pushes into `events`
    pub(crate) fn doaltarobj(&mut self, _id: ItemId, _events: &mut Vec<GameEvent>) {
        // the rule is D3's
    }
}

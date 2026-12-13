//! Pets made, tamed and fed (P1; C dog.c `dogfood`, `tamedog`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::{ActorId, ItemId};

use crate::events::GameEvent;
use crate::mon_types::DogFood;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `dogfood(mon, item)` (dog.c): how much `mon` likes `item`. Stub (P1):
    /// `MANFOOD`.
    // C: dog.c dogfood
    pub fn dogfood(&self, _mon: ActorId, _item: ItemId) -> DogFood {
        self.entered_stub("dogfood");
        DogFood::Manfood
    }

    /// C `tamedog(mon, item, givemsg)` (dog.c): tame `mon`, with `item` if it
    /// was fed one. True when it is tame now. Stub (P1): false.
    // C: dog.c tamedog
    pub fn tamedog(
        &mut self,
        _mon: ActorId,
        _item: Option<ItemId>,
        _givemsg: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("tamedog");
        false
    }
}

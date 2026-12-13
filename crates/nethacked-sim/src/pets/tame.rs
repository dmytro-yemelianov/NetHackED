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

    /// C `wary_dog(mon, was_dead)` (dog.c): a pet that dies or is left
    /// behind may come back wild. Stub (P1): nothing.
    // C: dog.c wary_dog
    pub fn wary_dog(&mut self, _mon: ActorId, _was_dead: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("wary_dog");
    }

    /// C `growl(mon)` (sounds.c): the sound of a seriously abused pet. Stub
    /// (P1): nothing.
    // C: sounds.c growl
    pub fn growl(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("growl");
    }

    /// C `maybe_gasp(mon)` (sounds.c): the hero attacked a peaceful in the
    /// sight of `mon`; the exclamation it makes, if any. Stub (P1): none.
    // C: sounds.c maybe_gasp
    pub fn maybe_gasp(&mut self, _mon: ActorId) -> Option<String> {
        self.entered_stub("maybe_gasp");
        None
    }
}

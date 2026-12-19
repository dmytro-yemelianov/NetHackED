//! A monster's other items (C muse.c). X1 wrote the seams; U3 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_arena::ItemId;

impl SimulationWorld {
    /// C `use_misc(mon)` (muse.c). Stub (U3): 0.
    // C: muse.c use_misc
    pub fn use_misc(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("use_misc");
        0
    }

    /// C `munstone(mon, by_you)` (muse.c). Stub (U3): false.
    // C: muse.c munstone
    pub fn munstone(&mut self, _mon: ActorId, _by_you: bool, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("munstone");
        false
    }

    /// C `munslime(mon, by_you)` (muse.c). Stub (U3): false.
    // C: muse.c munslime
    pub fn munslime(&mut self, _mon: ActorId, _by_you: bool, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("munslime");
        false
    }

    /// C `mon_consume_unstone(mon, obj, by_you, stoning)` (muse.c). Stub (U3): nothing.
    // C: muse.c mon_consume_unstone
    pub fn mon_consume_unstone(
        &mut self,
        _mon: ActorId,
        _obj: ItemId,
        _by_you: bool,
        _stoning: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mon_consume_unstone");
    }
}

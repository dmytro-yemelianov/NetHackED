//! Buried, thrown about and travelling objects, card D2.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ItemId;
use nethacked_types::Coord;

impl SimulationWorld {
    /// C `moverock`: `(dx, dy)` are C's `u.dx` and `u.dy`.
    // C: hack.c moverock
    // not modelled: all of it (D2)
    pub(crate) fn moverock(&mut self, (_dx, _dy): (i32, i32), _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("moverock");
        0
    }

    /// C `movobj`.
    // C: hack.c movobj
    // not modelled: all of it (D2)
    pub(crate) fn movobj(&mut self, _obj: ItemId, _to: Coord) {
        self.entered_stub("movobj");
    }
}

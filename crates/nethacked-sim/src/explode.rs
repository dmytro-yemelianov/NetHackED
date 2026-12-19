//! Explosions (C explode.c). X1 wrote the seams; R2 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_types::{Attack, Coord};

impl SimulationWorld {
    /// C `explode(at, kind, dam, olet, expltype)` (explode.c). Stub (R2): nothing.
    // C: explode.c explode
    pub fn explode(
        &mut self,
        _at: Coord,
        _kind: i32,
        _dam: i32,
        _olet: i32,
        _expltype: i32,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("explode");
    }

    /// C `mon_explodes(mon, mattk)` (explode.c). Stub (R2): nothing.
    // C: explode.c mon_explodes
    pub fn mon_explodes(&mut self, _mon: ActorId, _mattk: &Attack, _events: &mut Vec<GameEvent>) {
        self.entered_stub("mon_explodes");
    }
}

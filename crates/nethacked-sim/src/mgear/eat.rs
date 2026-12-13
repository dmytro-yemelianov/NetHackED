//! A monster eats what lies under it (G3; C dogmove.c, mon.c).
//!
//! The four return `bool` where C returns `int` (`meatbox` is void): true when
//! the monster ate and used its move.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `meatmetal(mon)` (mon.c): a rust monster eats the metal under it. Stub (G3): false.
    // C: mon.c meatmetal
    pub fn meatmetal(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("meatmetal");
        false
    }

    /// C `meatobj(mon)` (mon.c): a gelatinous cube eats the objects under it. Stub (G3): false.
    // C: mon.c meatobj
    pub fn meatobj(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("meatobj");
        false
    }

    /// C `meatcorpse(mon)` (mon.c): a corpse-eating monster eats the corpse under it. Stub (G3): false.
    // C: mon.c meatcorpse
    pub fn meatcorpse(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("meatcorpse");
        false
    }

    /// C `meatbox(mon)` (mon.c): a monster eats what is in the box under it. Stub (G3): false.
    // C: mon.c meatbox
    pub fn meatbox(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("meatbox");
        false
    }
}

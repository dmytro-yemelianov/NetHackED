//! Lycanthropes (C were.c). X1 wrote the seams; W1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;

impl SimulationWorld {
    /// C `set_ulycn(which)` (were.c). Stub (W1): sets `ulycn`.
    // C: were.c set_ulycn
    pub fn set_ulycn(&mut self, which: Option<Mndx>) {
        self.entered_stub("set_ulycn");
        self.plight.ulycn = which;
    }

    /// C `were_change(mon)` (were.c). Stub (W1): nothing.
    // C: were.c were_change
    pub fn were_change(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("were_change");
    }

    /// C `new_were(mon)` (were.c). Stub (W1): nothing.
    // C: were.c new_were
    pub fn new_were(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("new_were");
    }

    /// C `were_summon(ptr, yours)` (were.c). Stub (W1): 0.
    // C: were.c were_summon
    pub fn were_summon(&mut self, _ptr: Mndx, _yours: bool, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("were_summon");
        0
    }
}

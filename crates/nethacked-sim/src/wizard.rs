//! The Wizard of Yendor and the Amulet's pull (C wizard.c). X1 wrote the seams; Y1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;

impl SimulationWorld {
    /// C `amulet()` (wizard.c). Stub (Y1): nothing.
    // C: wizard.c amulet
    pub fn amulet(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("amulet");
    }

    /// C `tactics(mon)` (wizard.c). Stub (Y1): 0.
    // C: wizard.c tactics
    pub fn tactics(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("tactics");
        0
    }

    /// C `cuss(mon)` (wizard.c). Stub (Y1): nothing.
    // C: wizard.c cuss
    pub fn cuss(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("cuss");
    }

    /// C `nasty(summoner)` (wizard.c). Stub (Y1): 0.
    // C: wizard.c nasty
    pub fn nasty(&mut self, _summoner: Option<ActorId>, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("nasty");
        0
    }

    /// C `intervene()` (wizard.c). Stub (Y1): nothing.
    // C: wizard.c intervene
    pub fn intervene(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("intervene");
    }

    /// C `wizdeadorgone()` (wizard.c). Stub (Y1): nothing.
    // C: wizard.c wizdeadorgone
    pub fn wizdeadorgone(&mut self) {
        self.entered_stub("wizdeadorgone");
    }

    /// C `resurrect()` (wizard.c). Stub (Y1): nothing.
    // C: wizard.c resurrect
    pub fn resurrect(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("resurrect");
    }

    /// C `clonewiz()` (wizard.c). Stub (Y1): nothing.
    // C: wizard.c clonewiz
    pub fn clonewiz(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("clonewiz");
    }

    /// C `has_aggravatables(mon)` (wizard.c). Stub (Y1): false.
    // C: wizard.c has_aggravatables
    pub fn has_aggravatables(&mut self, _mon: ActorId) -> bool {
        self.entered_stub("has_aggravatables");
        false
    }
}

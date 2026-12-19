//! Touches that change the defender (C polyself.c, teleport.c, sit.c, mhitu.c). X1 wrote the seams; G2 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;

impl SimulationWorld {
    /// C `mon_poly(magr, mdef, dmg)` (polyself.c). Stub (G2): `dmg`.
    // C: polyself.c mon_poly
    pub fn mon_poly(
        &mut self,
        _magr: ActorId,
        _mdef: ActorId,
        dmg: i32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("mon_poly");
        dmg
    }

    /// C `u_teleport_mon(mon, feedback)` (teleport.c). Stub (G2): false.
    // C: teleport.c u_teleport_mon
    pub fn u_teleport_mon(
        &mut self,
        _mon: ActorId,
        _feedback: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("u_teleport_mon");
        false
    }

    /// C `attrcurse()` (sit.c). Stub (G2): nothing.
    // C: sit.c attrcurse
    pub fn attrcurse(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("attrcurse");
    }

    /// C `diseasemu(mon)` (mhitu.c). Stub (G2): false.
    // C: mhitu.c diseasemu
    pub fn diseasemu(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("diseasemu");
        false
    }
}

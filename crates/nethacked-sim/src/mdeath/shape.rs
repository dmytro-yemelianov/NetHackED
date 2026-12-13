//! Growth and shape (D2; C mon.c `newcham`, `grow_up`, `pm_to_cham`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `newcham(mon, mdat, flags)` (mon.c): `mon` changes shape, to `to` or
    /// at random. True when it changed. Stub (D2): false.
    // C: mon.c newcham
    pub fn newcham(
        &mut self,
        _mon: ActorId,
        _to: Option<Mndx>,
        _flags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("newcham");
        false
    }

    /// C `grow_up(mon, victim)` (mon.c): `mon` gains levels from a kill and
    /// may grow into a bigger kind. Stub (D2): nothing.
    // C: mon.c grow_up
    pub fn grow_up(
        &mut self,
        _mon: ActorId,
        _victim: Option<ActorId>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("grow_up");
    }

    /// C `pm_to_cham(pm)` (mondata.c): the shapeshifter class of a species, if
    /// it is one. Stub (D2): none.
    // C: mondata.c pm_to_cham
    pub fn pm_to_cham(&self, _species: Mndx) -> Option<Mndx> {
        self.entered_stub("pm_to_cham");
        None
    }

    /// C `decide_to_shapeshift(mon)` (mon.c): a shapeshifter picks a new
    /// shape, or goes back to its own. Stub (D2): nothing.
    // C: mon.c decide_to_shapeshift
    pub fn decide_to_shapeshift(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("decide_to_shapeshift");
    }

    /// C `vamprises(mon)` (mon.c): a vampire killed in another shape rises.
    /// True when it did. Stub (D2): false.
    // C: mon.c vamprises
    pub fn vamprises(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("vamprises");
        false
    }
}

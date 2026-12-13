//! The turn of a monster (T2; C monmove.c `dochugw`, `msg_mon_movement`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `dochugw(mon, chug)` (monmove.c): `dochug`, and the hero is told of
    /// a monster that comes into view. Stub (T2): nothing; the present turn
    /// code runs the monsters.
    // C: monmove.c dochugw
    pub fn dochugw(&mut self, _mon: ActorId, _chug: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("dochugw");
    }

    /// C `msg_mon_movement(mon, from)` (monmove.c): the line for a monster that
    /// moved in sight ("the jackal turns to flee"). Stub (T2): nothing.
    // C: monmove.c msg_mon_movement
    pub fn msg_mon_movement(&mut self, _mon: ActorId, _from: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("msg_mon_movement");
    }
}

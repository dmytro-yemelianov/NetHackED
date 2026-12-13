//! The turn of a monster (T2; C monmove.c `dochugw`, `msg_mon_movement`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::{ActorId, ItemId};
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

    /// C `unstuck(mon)` (mon.c): the hero is no longer held by or inside
    /// `mon`. Stub (T2): nothing.
    // C: mon.c unstuck
    pub fn unstuck(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("unstuck");
    }

    /// C `monflee(mon, fleetime, first, fleemsg)` (monmove.c): `mon` flees
    /// for `fleetime` turns. Stub (T2): nothing.
    // C: monmove.c monflee
    pub fn monflee(
        &mut self,
        _mon: ActorId,
        _fleetime: i32,
        _first: bool,
        _fleemsg: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("monflee");
    }

    /// C `bee_eat_jelly(mon, obj)` (monmove.c): 1 when `mon` died, 0 when it
    /// ate the jelly and lived, -1 when it did not eat it. Stub (T2): -1.
    // C: monmove.c bee_eat_jelly
    pub fn bee_eat_jelly(
        &mut self,
        _mon: ActorId,
        _obj: ItemId,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("bee_eat_jelly");
        -1
    }
}

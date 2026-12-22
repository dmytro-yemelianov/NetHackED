//! Locks (lock.c), card L1.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ItemId;
use nethacked_types::Coord;

impl SimulationWorld {
    /// C `autokey`.
    // C: lock.c autokey
    // not modelled: all of it (L1)
    pub(crate) fn autokey(&mut self, _opening: bool) -> Option<ItemId> {
        self.entered_stub("autokey");
        None
    }

    /// C `get_adjacent_loc`.
    // C: cmd.c get_adjacent_loc
    // not modelled: all of it (L1)
    pub(crate) fn get_adjacent_loc(
        &mut self,
        _prompt: Option<&str>,
        _emsg: &str,
        _at: Coord,
        _cc: &mut Option<Coord>,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("get_adjacent_loc");
        0
    }

    /// C `maybe_reset_pick`.
    // C: lock.c maybe_reset_pick
    // not modelled: all of it (L1)
    pub(crate) fn maybe_reset_pick(&mut self, _container: Option<ItemId>) {
        self.entered_stub("maybe_reset_pick");
    }

    /// C `obstructed`.
    // C: lock.c obstructed
    // not modelled: all of it (L1)
    pub(crate) fn obstructed(
        &mut self,
        _at: Coord,
        _quietly: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("obstructed");
        false
    }

    /// C `pick_lock`.
    // C: lock.c pick_lock
    // not modelled: all of it (L1)
    pub(crate) fn pick_lock(
        &mut self,
        _pick: ItemId,
        _at: Coord,
        _container: Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("pick_lock");
        0
    }

    /// C `picking_at`.
    // C: lock.c picking_at
    // not modelled: all of it (L1)
    pub(crate) fn picking_at(&self, _at: Coord) -> bool {
        self.entered_stub("picking_at");
        false
    }

    /// C `reset_pick`.
    // C: lock.c reset_pick
    // not modelled: all of it (L1)
    pub(crate) fn reset_pick(&mut self) {
        self.entered_stub("reset_pick");
    }

    /// C `stumble_on_door_mimic`.
    // C: lock.c stumble_on_door_mimic
    // not modelled: all of it (L1)
    pub(crate) fn stumble_on_door_mimic(
        &mut self,
        _at: Coord,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("stumble_on_door_mimic");
        false
    }

    /// C `doforce`.
    // C: lock.c doforce
    // not modelled: all of it (L1)
    pub(crate) fn doforce(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("doforce");
        false
    }
}

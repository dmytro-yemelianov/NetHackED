//! Rolling boulders, statue traps and Sokoban (trap.c), card T3.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::{ActorId, ItemId};
use nethacked_types::Coord;

/// C hack.h:1347: `launch_obj`'s `style`.
pub(crate) const ROLL: i32 = 0x01;
pub(crate) const LAUNCH_UNSEEN: i32 = 0x40;
pub(crate) const LAUNCH_KNOWN: i32 = 0x80;

impl SimulationWorld {
    /// C `activate_statue_trap`.
    // C: trap.c activate_statue_trap
    // not modelled: all of it (T3)
    pub(crate) fn activate_statue_trap(
        &mut self,
        _trap: Option<Coord>,
        _at: Coord,
        _shatter: bool,
        _events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        self.entered_stub("activate_statue_trap");
        None
    }

    /// C `force_launch_placement`.
    // C: trap.c force_launch_placement
    // not modelled: all of it (T3)
    pub(crate) fn force_launch_placement(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("force_launch_placement");
    }

    /// C `keep_saddle_with_steedcorpse`.
    // C: trap.c keep_saddle_with_steedcorpse
    // not modelled: all of it (T3)
    pub(crate) fn keep_saddle_with_steedcorpse(
        &mut self,
        _steed_mid: u32,
        _objchn: &[ItemId],
        _saddle: ItemId,
    ) -> bool {
        self.entered_stub("keep_saddle_with_steedcorpse");
        false
    }

    /// C `launch_in_progress`.
    // C: trap.c launch_in_progress
    // not modelled: all of it (T3)
    pub(crate) fn launch_in_progress(&self) -> bool {
        self.entered_stub("launch_in_progress");
        false
    }

    /// C `launch_obj`.
    // C: trap.c launch_obj
    // not modelled: all of it (T3)
    pub(crate) fn launch_obj(
        &mut self,
        _otyp: i32,
        _from: Coord,
        _to: Coord,
        _style: i32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("launch_obj");
        0
    }

    /// C `maybe_finish_sokoban`.
    // C: trap.c maybe_finish_sokoban
    // not modelled: all of it (T3)
    pub(crate) fn maybe_finish_sokoban(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("maybe_finish_sokoban");
    }

    /// C `mk_trap_statue`.
    // C: trap.c mk_trap_statue
    // not modelled: all of it (T3)
    pub(crate) fn mk_trap_statue(&mut self, _at: Coord) {
        self.entered_stub("mk_trap_statue");
    }

    /// C `mkroll_launch`.
    // C: trap.c mkroll_launch
    // not modelled: all of it (T3)
    pub(crate) fn mkroll_launch(
        &mut self,
        _trap: Coord,
        _at: Coord,
        _otyp: i32,
        _ocount: i64,
    ) -> i32 {
        self.entered_stub("mkroll_launch");
        0
    }

    /// C `sokoban_guilt`.
    // C: trap.c sokoban_guilt
    // not modelled: all of it (T3)
    pub(crate) fn sokoban_guilt(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("sokoban_guilt");
    }
}

//! Each trap's effect (trap.c), card T2.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_types::Coord;

impl SimulationWorld {
    /// C `avoid_trap_andor_region`.
    // C: trap.c avoid_trap_andor_region
    // not modelled: all of it (T2)
    pub(crate) fn avoid_trap_andor_region(
        &mut self,
        _at: Coord,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("avoid_trap_andor_region");
        false
    }

    /// C `climb_pit`.
    // C: trap.c climb_pit
    // not modelled: all of it (T2)
    pub(crate) fn climb_pit(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("climb_pit");
    }

    /// C `domove_fight_web`.
    // C: hack.c domove_fight_web
    // not modelled: all of it (T2)
    pub(crate) fn domove_fight_web(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("domove_fight_web");
        false
    }

    /// C `fill_pit`.
    // C: trap.c fill_pit
    // not modelled: all of it (T2)
    pub(crate) fn fill_pit(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("fill_pit");
    }

    /// C `trapeffect_hole`.
    // C: trap.c trapeffect_hole
    // not modelled: all of it (T2)
    pub(crate) fn trapeffect_hole(
        &mut self,
        _mon: ActorId,
        _trap: Coord,
        _trflags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("trapeffect_hole");
        0
    }

    /// C `trapeffect_landmine`.
    // C: trap.c trapeffect_landmine
    // not modelled: all of it (T2)
    pub(crate) fn trapeffect_landmine(
        &mut self,
        _mon: ActorId,
        _trap: Coord,
        _trflags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("trapeffect_landmine");
        0
    }

    /// C `trapeffect_level_telep`.
    // C: trap.c trapeffect_level_telep
    // not modelled: all of it (T2)
    pub(crate) fn trapeffect_level_telep(
        &mut self,
        _mon: ActorId,
        _trap: Coord,
        _trflags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("trapeffect_level_telep");
        0
    }

    /// C `trapeffect_magic_portal`.
    // C: trap.c trapeffect_magic_portal
    // not modelled: all of it (T2)
    pub(crate) fn trapeffect_magic_portal(
        &mut self,
        _mon: ActorId,
        _trap: Coord,
        _trflags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("trapeffect_magic_portal");
        0
    }

    /// C `trapeffect_pit`.
    // C: trap.c trapeffect_pit
    // not modelled: all of it (T2)
    pub(crate) fn trapeffect_pit(
        &mut self,
        _mon: ActorId,
        _trap: Coord,
        _trflags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("trapeffect_pit");
        0
    }

    /// C `trapeffect_rolling_boulder_trap`.
    // C: trap.c trapeffect_rolling_boulder_trap
    // not modelled: all of it (T2)
    pub(crate) fn trapeffect_rolling_boulder_trap(
        &mut self,
        _mon: ActorId,
        _trap: Coord,
        _trflags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("trapeffect_rolling_boulder_trap");
        0
    }

    /// C `trapeffect_statue_trap`.
    // C: trap.c trapeffect_statue_trap
    // not modelled: all of it (T2)
    pub(crate) fn trapeffect_statue_trap(
        &mut self,
        _mon: ActorId,
        _trap: Coord,
        _trflags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("trapeffect_statue_trap");
        0
    }

    /// C `trapeffect_telep_trap`.
    // C: trap.c trapeffect_telep_trap
    // not modelled: all of it (T2)
    pub(crate) fn trapeffect_telep_trap(
        &mut self,
        _mon: ActorId,
        _trap: Coord,
        _trflags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("trapeffect_telep_trap");
        0
    }

    /// C `trapeffect_vibrating_square`.
    // C: trap.c trapeffect_vibrating_square
    // not modelled: all of it (T2)
    pub(crate) fn trapeffect_vibrating_square(
        &mut self,
        _mon: ActorId,
        _trap: Coord,
        _trflags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("trapeffect_vibrating_square");
        0
    }

    /// C `trapeffect_web`.
    // C: trap.c trapeffect_web
    // not modelled: all of it (T2)
    pub(crate) fn trapeffect_web(
        &mut self,
        _mon: ActorId,
        _trap: Coord,
        _trflags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("trapeffect_web");
        0
    }

    /// C `trapmove`.
    // C: hack.c trapmove
    // not modelled: all of it (T2)
    pub(crate) fn trapmove(
        &mut self,
        _at: Coord,
        _desttrap: Option<Coord>,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("trapmove");
        false
    }
}

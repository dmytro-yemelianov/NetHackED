//! Teleporting and changing level, card E1.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::{ActorId, ItemId};
use nethacked_types::Coord;

impl SimulationWorld {
    /// C `deferred_goto`.
    // C: do.c deferred_goto
    // not modelled: all of it (E1)
    pub(crate) fn deferred_goto(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("deferred_goto");
    }

    /// C `domagicportal`.
    // C: teleport.c domagicportal
    // not modelled: all of it (E1)
    pub(crate) fn domagicportal(&mut self, _trap: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("domagicportal");
    }

    /// C `dotele`.
    // C: teleport.c dotele
    // not modelled: all of it (E1)
    pub(crate) fn dotele(&mut self, _break_the_rules: bool, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("dotele");
        0
    }

    /// C `level_tele_trap`.
    // C: teleport.c level_tele_trap
    // not modelled: all of it (E1)
    pub(crate) fn level_tele_trap(
        &mut self,
        _trap: Coord,
        _trflags: u32,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("level_tele_trap");
    }

    /// C `m_blocks_teleporting`.
    // C: teleport.c m_blocks_teleporting
    // not modelled: all of it (E1)
    pub(crate) fn m_blocks_teleporting(&self, _mon: ActorId) -> bool {
        self.entered_stub("m_blocks_teleporting");
        false
    }

    /// C `mlevel_tele_trap`.
    // C: teleport.c mlevel_tele_trap
    // not modelled: all of it (E1)
    pub(crate) fn mlevel_tele_trap(
        &mut self,
        _mon: ActorId,
        _trap: Option<Coord>,
        _force_it: bool,
        _in_sight: i32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("mlevel_tele_trap");
        0
    }

    /// C `mtele_trap`.
    // C: teleport.c mtele_trap
    // not modelled: all of it (E1)
    pub(crate) fn mtele_trap(
        &mut self,
        _mon: ActorId,
        _trap: Coord,
        _in_sight: i32,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mtele_trap");
    }

    /// C `rloco`.
    // C: teleport.c rloco
    // not modelled: all of it (E1)
    pub(crate) fn rloco(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("rloco");
        false
    }

    /// C `schedule_goto`.
    // C: do.c schedule_goto
    // not modelled: all of it (E1)
    pub(crate) fn schedule_goto(
        &mut self,
        _dlev: (i16, i16),
        _utotype_flags: u32,
        _pre: Option<&str>,
        _post: Option<&str>,
    ) {
        self.entered_stub("schedule_goto");
    }

    /// C `tele_jump_ok`.
    // C: teleport.c tele_jump_ok
    // not modelled: all of it (E1)
    pub(crate) fn tele_jump_ok(&self, _from: Coord, _to: Coord) -> bool {
        self.entered_stub("tele_jump_ok");
        true
    }

    /// C `tele_trap`.
    // C: teleport.c tele_trap
    // not modelled: all of it (E1)
    pub(crate) fn tele_trap(&mut self, _trap: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("tele_trap");
    }

    /// C `teleport_pet`.
    // C: teleport.c teleport_pet
    // not modelled: all of it (E1)
    pub(crate) fn teleport_pet(
        &mut self,
        _mon: ActorId,
        _force_it: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("teleport_pet");
        false
    }

    /// C `temperature_change_msg`.
    // C: do.c temperature_change_msg
    // not modelled: all of it (E1)
    pub(crate) fn temperature_change_msg(
        &mut self,
        _prev_temperature: i32,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("temperature_change_msg");
    }

    /// C `dotelecmd`.
    // C: teleport.c dotelecmd
    // not modelled: all of it (E1)
    pub(crate) fn dotelecmd(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("dotelecmd");
        false
    }
}

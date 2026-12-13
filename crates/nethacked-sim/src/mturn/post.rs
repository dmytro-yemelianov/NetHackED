//! After the step (T1; C monmove.c `postmov`, `m_postmove_effect`, `m_break_boulder`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::mon_types::{DoorTools, MMove};
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `postmov(mon, ..)` (monmove.c): doors opened, unlocked, broken and
    /// flowed under, digging, webs. `from` is where the step began, `mmoved`
    /// what `m_move` found, `seen` whether the hero saw it, `can` its tools as
    /// they are at the call. Stub (T1): returns `mmoved`.
    // C: monmove.c postmov
    pub fn postmov(
        &mut self,
        _mon: ActorId,
        _from: Coord,
        mmoved: MMove,
        _seen: bool,
        _can: DoorTools,
        _events: &mut Vec<GameEvent>,
    ) -> MMove {
        self.entered_stub("postmov");
        mmoved
    }

    /// C `m_postmove_effect(mon)` (monmove.c): what a step leaves behind
    /// (a trail of slime, fire). Stub (T1): nothing.
    // C: monmove.c m_postmove_effect
    pub fn m_postmove_effect(&mut self, _mon: ActorId) {
        self.entered_stub("m_postmove_effect");
    }

    /// C `m_break_boulder(mon, x, y)` (monmove.c): a giant breaks the boulder
    /// at `at`. Stub (T1): nothing.
    // C: monmove.c m_break_boulder
    pub fn m_break_boulder(&mut self, _mon: ActorId, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("m_break_boulder");
    }

    /// C `mb_trapped(mon, canseeit)` (monmove.c): the booby-trapped door
    /// that `mon` opened goes off. True when `mon` dies. Stub (T1): false.
    // C: monmove.c mb_trapped
    pub fn mb_trapped(
        &mut self,
        _mon: ActorId,
        _canseeit: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("mb_trapped");
        false
    }
}

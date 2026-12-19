//! Rays and breath (C zap.c `buzz`, `dobuzz`, `resist`). X1 wrote the seams; R1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_types::{Attack, Coord};

impl SimulationWorld {
    /// C `buzz(kind, nd, at, dx, dy)` (zap.c). Stub (R1): nothing.
    // C: zap.c buzz
    pub fn buzz(
        &mut self,
        _kind: i32,
        _nd: i32,
        _at: Coord,
        _dx: i32,
        _dy: i32,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("buzz");
    }

    /// C `dobuzz(kind, nd, at, dx, dy, sayhit, saymiss, forcemiss)` (zap.c). Stub (R1): nothing.
    // C: zap.c dobuzz
    #[allow(clippy::too_many_arguments)]
    pub fn dobuzz(
        &mut self,
        _kind: i32,
        _nd: i32,
        _at: Coord,
        _dx: i32,
        _dy: i32,
        _sayhit: bool,
        _saymiss: bool,
        _forcemiss: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("dobuzz");
    }

    /// C `resist(mon, oclass, damage, tell)` (zap.c). Stub (R1): false.
    // C: zap.c resist
    pub fn resist(
        &mut self,
        _mon: ActorId,
        _oclass: i32,
        _damage: i32,
        _tell: i32,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("resist");
        false
    }

    /// C `ureflects(fmt, what)` (zap.c). Stub (R1): false.
    // C: zap.c ureflects
    pub fn ureflects(
        &mut self,
        _fmt: &str,
        _what: Option<&str>,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("ureflects");
        false
    }

    /// C `breamu(mon, mattk)` (mthrowu.c). Stub (R1): the split part of `monster_ranged_breath`.
    // C: mthrowu.c breamu
    pub fn breamu(&mut self, mon: ActorId, mattk: &Attack, events: &mut Vec<GameEvent>) -> MAttk {
        self.entered_stub("breamu");
        if let Some(rec) = self.arena.actors.get(mon).cloned() {
            let pc = self.hero_coord();
            self.monster_breath_lined_up(mon, &rec, mattk, pc, events);
        }
        MAttk::MISS
    }

    /// C `breamm(magr, mattk, mdef)` (mthrowu.c). Stub (R1): a miss.
    // C: mthrowu.c breamm
    pub fn breamm(
        &mut self,
        _magr: ActorId,
        _mattk: &Attack,
        _mdef: ActorId,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("breamm");
        MAttk::MISS
    }
}

//! Stoning, sliming, sickness, sleep and paralysis (C potion.c, timeout.c, mon.c, mhitm.c). X1 wrote the seams; D2 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_types::Attack;

impl SimulationWorld {
    /// C `sleep_monst(mon, amt, how)` (mhitm.c). Stub (D2): false.
    // C: mhitm.c sleep_monst
    pub fn sleep_monst(
        &mut self,
        _mon: ActorId,
        _amt: i32,
        _how: i32,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("sleep_monst");
        false
    }

    /// C `paralyze_monst(mon, amt)` (mhitm.c). Stub (D2): nothing.
    // C: mhitm.c paralyze_monst
    pub fn paralyze_monst(&mut self, _mon: ActorId, _amt: i32) {
        self.entered_stub("paralyze_monst");
    }

    /// C `make_stoned(time, msg, killedby, killer)` (potion.c). Stub (D2): nothing.
    // C: potion.c make_stoned
    pub fn make_stoned(
        &mut self,
        _time: i64,
        _msg: Option<&str>,
        _killedby: i32,
        _killer: Option<&str>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("make_stoned");
    }

    /// C `make_slimed(time, msg)` (potion.c). Stub (D2): nothing.
    // C: potion.c make_slimed
    pub fn make_slimed(&mut self, _time: i64, _msg: Option<&str>, _events: &mut Vec<GameEvent>) {
        self.entered_stub("make_slimed");
    }

    /// C `make_sick(time, cause, talk, kind)` (potion.c). Stub (D2): today's `hero_make_sick`.
    // C: potion.c make_sick
    pub fn make_sick(
        &mut self,
        time: i64,
        _cause: Option<&str>,
        _talk: bool,
        _kind: i32,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("make_sick");
        self.hero_make_sick(time.max(0) as u32, events);
    }

    /// C `burn_away_slime()` (timeout.c). Stub (D2): the core crate's `cure_sliming`.
    // C: timeout.c burn_away_slime
    pub fn burn_away_slime(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("burn_away_slime");
        nethacked_core::afflictions::cure_sliming(&mut self.hero);
    }

    /// C `monstone(mon)` (mon.c). Stub (D2): today's death.
    // C: mon.c monstone
    pub fn monstone(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.entered_stub("monstone");
        self.mondead(mon, events);
    }

    /// C `mon_to_stone(mon)` (mon.c). Stub (D2): false.
    // C: mon.c mon_to_stone
    pub fn mon_to_stone(&mut self, _mon: ActorId) -> bool {
        self.entered_stub("mon_to_stone");
        false
    }

    /// C `do_stone_u(mon)` (mhitu.c). Stub (D2): 0.
    // C: mhitu.c do_stone_u
    pub fn do_stone_u(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("do_stone_u");
        0
    }

    /// C `do_stone_mon(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D2): nothing.
    // C: uhitm.c do_stone_mon
    pub fn do_stone_mon(
        &mut self,
        _magr: ActorId,
        _mattk: &Attack,
        _mdef: ActorId,
        _mhm: &mut MhitmData,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("do_stone_mon");
    }

    /// C `mhitm_really_poison(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D2): nothing.
    // C: uhitm.c mhitm_really_poison
    pub fn mhitm_really_poison(
        &mut self,
        _magr: ActorId,
        _mattk: &Attack,
        _mdef: ActorId,
        _mhm: &mut MhitmData,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_really_poison");
    }
}

//! Missiles, spit, knockback and hurtling (C mthrowu.c, uhitm.c). X1 wrote the seams; M1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_arena::ItemId;
use nethacked_data::attack_tables::HALLUBLASTS;
use nethacked_types::{Attack, Coord};

impl SimulationWorld {
    /// C `thrwmu(mon)` (mthrowu.c). Stub (M1): nothing.
    // C: mthrowu.c thrwmu
    pub fn thrwmu(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("thrwmu");
    }

    /// C `spitmu(mon, mattk)` (mthrowu.c). Stub (M1): a miss.
    // C: mthrowu.c spitmu
    pub fn spitmu(
        &mut self,
        _mon: ActorId,
        _mattk: &Attack,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("spitmu");
        MAttk::MISS
    }

    /// C `thrwmm(magr, mdef)` (mthrowu.c). Stub (M1): a miss.
    // C: mthrowu.c thrwmm
    pub fn thrwmm(
        &mut self,
        _magr: ActorId,
        _mdef: ActorId,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("thrwmm");
        MAttk::MISS
    }

    /// C `spitmm(magr, mattk, mdef)` (mthrowu.c). Stub (M1): a miss.
    // C: mthrowu.c spitmm
    pub fn spitmm(
        &mut self,
        _magr: ActorId,
        _mattk: &Attack,
        _mdef: ActorId,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("spitmm");
        MAttk::MISS
    }

    /// C `m_throw(mon, from, dx, dy, range, item)` (mthrowu.c). Stub (M1): nothing.
    // C: mthrowu.c m_throw
    #[allow(clippy::too_many_arguments)]
    pub fn m_throw(
        &mut self,
        _mon: ActorId,
        _from: Coord,
        _dx: i32,
        _dy: i32,
        _range: i32,
        _item: ItemId,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("m_throw");
    }

    /// C `m_lined_up(mtarg, mon)` (mthrowu.c). Stub (M1): today's `lined_up` when `mtarg` is the hero, else `false`.
    // C: mthrowu.c m_lined_up
    pub fn m_lined_up(&mut self, mtarg: ActorId, mon: ActorId) -> bool {
        self.entered_stub("m_lined_up");
        mtarg == self.player_id && self.lined_up(mon)
    }

    /// C `rnd_hallublast()` (mthrowu.c). Stub (M1): the first of `HALLUBLASTS`.
    // C: mthrowu.c rnd_hallublast
    pub fn rnd_hallublast(&mut self) -> &'static str {
        self.entered_stub("rnd_hallublast");
        HALLUBLASTS[0]
    }

    /// C `hurtle(dx, dy, range, verbose)` (mthrowu.c). Stub (M1): nothing.
    // C: mthrowu.c hurtle
    pub fn hurtle(
        &mut self,
        _dx: i32,
        _dy: i32,
        _range: i32,
        _verbose: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("hurtle");
    }

    /// C `mhurtle(mon, dx, dy, range)` (mthrowu.c). Stub (M1): nothing.
    // C: mthrowu.c mhurtle
    pub fn mhurtle(
        &mut self,
        _mon: ActorId,
        _dx: i32,
        _dy: i32,
        _range: i32,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhurtle");
    }

    /// C `mhitm_knockback(magr, mdef, mattk, hitflags, weapon_used)` (uhitm.c). Stub (M1): false.
    // C: uhitm.c mhitm_knockback
    pub fn mhitm_knockback(
        &mut self,
        _magr: ActorId,
        _mdef: ActorId,
        _mattk: &Attack,
        _hitflags: &mut MAttk,
        _weapon_used: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("mhitm_knockback");
        false
    }
}

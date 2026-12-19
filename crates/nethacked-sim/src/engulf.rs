//! Engulfing, gazes between monsters and passive answers (C mhitu.c, mhitm.c, uhitm.c). X1 wrote the seams; E1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MAttk;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_arena::ItemId;
use nethacked_types::{Attack, AttackType};

impl SimulationWorld {
    /// C `gulpmu(mon, mattk)` (mhitu.c). Stub (E1): a miss.
    // C: mhitu.c gulpmu
    pub fn gulpmu(
        &mut self,
        _mon: ActorId,
        _mattk: &Attack,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("gulpmu");
        MAttk::MISS
    }

    /// C `gazemm(magr, mattk, mdef)` (mhitm.c). Stub (E1): a miss.
    // C: mhitm.c gazemm
    pub fn gazemm(
        &mut self,
        _magr: ActorId,
        _mattk: &Attack,
        _mdef: ActorId,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("gazemm");
        MAttk::MISS
    }

    /// C `gulpmm(magr, mattk, mdef)` (mhitm.c). Stub (E1): a miss.
    // C: mhitm.c gulpmm
    pub fn gulpmm(
        &mut self,
        _magr: ActorId,
        _mattk: &Attack,
        _mdef: ActorId,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("gulpmm");
        MAttk::MISS
    }

    /// C `passiveum(olddata, mon, mattk)` (mhitu.c). Stub (E1): a hit, as
    /// C answers for a form with no passive attack (mhitu.c:2448-2449).
    // C: mhitu.c passiveum
    pub fn passiveum(
        &mut self,
        _olddata: Option<Mndx>,
        _mon: ActorId,
        _mattk: &Attack,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("passiveum");
        MAttk::HIT
    }

    /// C `passivemm(magr, mdef, mhitb, mdead, mwep)` (mhitm.c). Stub (E1):
    /// `mdead | mhit`, as C answers for a defender with no passive attack
    /// (mhitm.c:1317-1319).
    // C: mhitm.c passivemm
    pub fn passivemm(
        &mut self,
        _magr: ActorId,
        _mdef: ActorId,
        mhitb: bool,
        mdead: i32,
        _mwep: Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("passivemm");
        let mhit = if mhitb { MAttk::HIT } else { MAttk::MISS };
        MAttk(mdead as u32) | mhit
    }

    /// C `passive(mon, weapon, mhitb, malive, aatyp, wep_was_destroyed)` (uhitm.c). Stub (E1): 0.
    // C: uhitm.c passive
    #[allow(clippy::too_many_arguments)]
    pub fn passive(
        &mut self,
        _mon: ActorId,
        _weapon: Option<ItemId>,
        _mhitb: bool,
        _malive: bool,
        _aatyp: AttackType,
        _wep_was_destroyed: bool,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("passive");
        0
    }

    /// C `passive_obj(mon, obj, mattk)` (uhitm.c). Stub (E1): nothing.
    // C: uhitm.c passive_obj
    pub fn passive_obj(
        &mut self,
        _mon: ActorId,
        _obj: Option<ItemId>,
        _mattk: Option<&Attack>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("passive_obj");
    }

    /// C `expels(mon, mdat, message)` (mhitu.c). Stub (E1): nothing.
    // C: mhitu.c expels
    pub fn expels(
        &mut self,
        _mon: ActorId,
        _mdat: Option<Mndx>,
        _message: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("expels");
    }
}

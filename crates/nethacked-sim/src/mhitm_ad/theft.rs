//! The handlers of C's `mhitm_ad_*` of card G1 (uhitm.c). X1 wrote the stubs; G1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_types::Attack;

impl SimulationWorld {
    /// C `mhitm_ad_sgld(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_sgld
    pub fn mhitm_ad_sgld(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_sgld");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_sedu(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_sedu
    pub fn mhitm_ad_sedu(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_sedu");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_samu(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_samu
    pub fn mhitm_ad_samu(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_samu");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_ssex(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_ssex
    pub fn mhitm_ad_ssex(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_ssex");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }
}

//! The handlers of C's `mhitm_ad_*` of card D1 (uhitm.c). X1 wrote the stubs; D1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_types::Attack;

impl SimulationWorld {
    /// C `mhitm_ad_fire(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_fire
    pub fn mhitm_ad_fire(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_fire");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_cold(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_cold
    pub fn mhitm_ad_cold(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_cold");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_elec(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_elec
    pub fn mhitm_ad_elec(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_elec");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_acid(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_acid
    pub fn mhitm_ad_acid(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_acid");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_rust(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_rust
    pub fn mhitm_ad_rust(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_rust");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_corr(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_corr
    pub fn mhitm_ad_corr(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_corr");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_dcay(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_dcay
    pub fn mhitm_ad_dcay(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_dcay");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_ench(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_ench
    pub fn mhitm_ad_ench(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_ench");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_dren(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D1): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_dren
    pub fn mhitm_ad_dren(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_dren");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }
}

//! Handlers of D2: what happens to the body (C mhitu.c `u_slow_down`, the
//! `mdef == &gy.youmonst` branches of uhitm.c `mhitm_ad_slow` and `mhitm_ad_ston`).

use crate::mhitm_ad::MhitmData;
use nethacked_arena::ActorId;
use nethacked_data::{MonsterSpeciesId, Prop};
use nethacked_i18n::Messages;
use nethacked_types::Attack;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `u_slow_down`: intrinsic speed is gone; "You slow down.", or
    /// with speed left from worn items "Your quickness feels less
    /// natural."; Dex is abused.
    // C: mhitu.c u_slow_down
    pub(crate) fn u_slow_down(&mut self, events: &mut Vec<GameEvent>) {
        self.hero_props.get_mut(Prop::Fast).intrinsic = 0; // C HFast = 0L
        say(events, Messages::slow_down(self.fast(), self.locale));
        self.exercise(Attr::Dex, false, events);
    }

    /// C `Upolyd && touch_petrifies(youmonst.data)`.
    pub(crate) fn hero_touch_petrifies(&self) -> bool {
        self.hero.polymorph.is_some()
            && self.youmonst_data().is_some_and(|d| {
                matches!(
                    d.id,
                    Some(MonsterSpeciesId::COCKATRICE | MonsterSpeciesId::CHICKATRICE)
                )
            })
    }
}

impl SimulationWorld {
    /// C `mhitm_ad_drst(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_drst
    pub fn mhitm_ad_drst(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_drst");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_drli(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_drli
    pub fn mhitm_ad_drli(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_drli");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_ston(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_ston
    pub fn mhitm_ad_ston(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_ston");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_slee(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_slee
    pub fn mhitm_ad_slee(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_slee");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_plys(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_plys
    pub fn mhitm_ad_plys(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_plys");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_slow(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_slow
    pub fn mhitm_ad_slow(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_slow");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_conf(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_conf
    pub fn mhitm_ad_conf(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_conf");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_stun(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_stun
    pub fn mhitm_ad_stun(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_stun");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_blnd(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_blnd
    pub fn mhitm_ad_blnd(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_blnd");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_slim(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_slim
    pub fn mhitm_ad_slim(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_slim");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_deth(magr, mattk, mdef, mhm)` (uhitm.c). Stub (D2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_deth
    pub fn mhitm_ad_deth(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_deth");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }
}

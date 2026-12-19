//! The longer branches of D2's handlers (C uhitm.c `mhitm_ad_drst`,
//! `mhitm_ad_drli`, `mhitm_ad_ston`, `mhitm_ad_blnd`, `mhitm_ad_slim`,
//! `mhitm_ad_stun`) and what they ask.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{
    flaming, is_demon, is_undead, is_were, noncorporeal, nonliving, slimeproof,
};
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_data::Prop;
use nethacked_i18n::{Gait, Locale, Messages};
use nethacked_types::{Attack, DamageType as D};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::makemon::STRAT_WAITFORU;
use crate::mdeath::{NC_SHOW_MSG, NO_NC_FLAGS, XKILL_NOMSG};
use crate::mhitm_ad::MhitmData;
use crate::mon_types::MAttk;
use crate::monmove::gait::gait;
use crate::world::{say, SimulationWorld};

use super::SICK_NONVOMITABLE;

impl SimulationWorld {
    /// C `resists_drli(mon)` of a monster.
    // C: mondata.c resists_drli
    pub(crate) fn resists_drli(&self, mon: ActorId) -> bool {
        let Some(ptr) = self.mdat(mon) else {
            return false;
        };
        let kind = is_undead(ptr) || is_demon(ptr) || is_were(ptr);
        kind || ptr.id == Some(Pm::DEATH)
            || self.is_vampshifter(mon)
            || self.defended(mon, D::DrainLife)
    }

    /// The hero's `diseasemu(mdat)`, for `hero_make_sick`: G2 ports
    /// diseasemu itself; until F1 calls it, this is its body.
    // C: mhitu.c diseasemu
    pub(crate) fn diseasemu_sick(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.h_or_e(Prop::SickRes) {
            say(events, Messages::slight_illness(self.locale));
            return false;
        }
        let sick = i64::from(self.uprop(Prop::Sick).intrinsic);
        let t = match sick {
            0 => i64::from(self.rn1(self.acurr(Attr::Con) as u32, 20)),
            _ => sick / 3 + 1,
        };
        // not modelled: the cause, mdat's name, for the delayed killer
        self.make_sick(t, None, true, SICK_NONVOMITABLE, events);
        true
    }

    /// mhitm_ad_drst's uhitm branch, once the poison took.
    // C: uhitm.c mhitm_ad_drst
    pub(crate) fn poison_by_hero(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let subj = self.mon_poisons_subj(magr, mattk);
        say(events, &Messages::your_attack_poisoned(subj, self.locale));
        if self.mon_resists_elem(mdef, Prop::PoisonRes) {
            let text = Messages::poison_doesnt_affect(&self.monster_view(mdef), self.locale);
            say(events, &text);
        } else if self.rn2(10) == 0 {
            say(events, Messages::poison_was_deadly(true, self.locale));
            mhm.damage = self.arena.actors[mdef].hp as i32;
        } else {
            mhm.damage += self.rn1(10, 6);
        }
    }

    /// C's floor on a drained `mhpmax`: `m_lev + 1`.
    // C: uhitm.c mhitm_ad_drli
    fn drain_mhpmax(&mut self, mon: ActorId, dmg: i32) {
        let m = &mut self.arena.actors[mon];
        let (max, lev) = (i64::from(m.max_hp), i64::from(m.level));
        if max - i64::from(dmg) > lev {
            m.max_hp = (max - i64::from(dmg)) as u32;
        } else if max > lev {
            m.max_hp = (lev + 1) as u32;
        }
    }

    /// mhitm_ad_drli's uhitm branch: the hero drains a level.
    // C: uhitm.c mhitm_ad_drli
    pub(crate) fn drli_by_hero(
        &mut self,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let magr = self.player_id;
        if self.rn2(3) != 0
            || self.resists_drli(mdef)
            || self.defended(mdef, D::DrainLife)
            || self.mhitm_mgc_atk_negated(magr, mdef, true, events)
        {
            return;
        }
        mhm.damage = self.d(2, 6) as i32; // Stormbringer uses monhp_per_lvl
        let view = self.monster_view(mdef);
        say(events, &Messages::becomes_weaker(&view, self.locale));
        self.drain_mhpmax(mdef, mhm.damage);
        let m = &mut self.arena.actors[mdef];
        m.hp = m.hp.saturating_sub(mhm.damage as u32);
        if self.deadmonster(mdef) || self.arena.actors[mdef].level == 0 {
            let gone = self.mdat(mdef).is_some_and(nonliving);
            say(
                events,
                &Messages::drained_to_death(&view, gone, self.locale),
            );
            self.xkilled(mdef, XKILL_NOMSG, events);
        } else {
            self.arena.actors[mdef].level -= 1;
        }
        mhm.damage = 0; // damage has already been inflicted
    }

    /// mhitm_ad_drli's mhitm branch; Death's touch comes here.
    // C: uhitm.c mhitm_ad_drli
    pub(crate) fn drli_mhitm(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let is_death = mattk.ad == D::Death;
        if !is_death
            && (self.rn2(3) != 0
                || self.resists_drli(mdef)
                || self.defended(mdef, D::DrainLife)
                || self.mhitm_mgc_atk_negated(magr, mdef, true, events))
        {
            return;
        }
        if !is_death {
            mhm.damage = self.d(2, 6) as i32;
        }
        if self.attack.vis && self.canspotmon(&self.arena.actors[mdef]) {
            let view = self.monster_view(mdef);
            say(events, &Messages::becomes_weaker(&view, self.locale));
        }
        self.drain_mhpmax(mdef, mhm.damage);
        let m = &mut self.arena.actors[mdef];
        if m.level == 0 {
            mhm.damage = m.hp as i32; // automatic kill if drained past level 0
        } else {
            m.level -= 1;
        }
    }

    /// mhitm_ad_ston's mhitu branch: the hiss, and one time in ten the
    /// stoning.
    // C: uhitm.c mhitm_ad_ston
    pub(crate) fn ston_hits_hero(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let slot = self.mattk_slot(magr, mattk);
        self.hitmsg(magr, mattk, slot, events);
        if self.rn2(3) != 0 {
            return;
        }
        let view = self.monster_view(magr);
        let hear = self.you_hear();
        if self.arena.actors[magr].is_cancelled {
            if let Some(hear) = hear.filter(|_| !self.deaf()) {
                say(events, &Messages::hear_a_cough(hear, &view, self.locale));
            }
            return;
        }
        if self.hallucination() && !self.blind() {
            // not modelled: Soundeffect(se_cockatrice_hiss, 50) (sound)
            if let Some(hear) = hear {
                say(events, &Messages::hear_hissing(hear, self.locale));
            }
            say(events, &Messages::cockatrice_face(&view, true, self.locale));
        } else if !self.deaf() {
            if let Some(hear) = hear {
                say(
                    events,
                    &Messages::hear_mon_hissing(hear, &view, self.locale),
                );
            }
        } else if !self.blind() {
            say(
                events,
                &Messages::cockatrice_face(&view, false, self.locale),
            );
        }
        // not modelled: `|| flags.moonphase == NEW_MOON`: the engine keeps
        // no phase of the moon (reported); rn2(10) is drawn either way
        if self.rn2(10) == 0 && self.do_stone_u(magr, events) != 0 {
            mhm.hitflags = MAttk::HIT;
            mhm.done = true;
        }
    }

    /// mhitm_ad_blnd's mhitm branch.
    // C: uhitm.c mhitm_ad_blnd
    pub(crate) fn blnd_mhitm(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.can_blnd(magr, mdef, mattk.at) {
            return;
        }
        let d = &self.arena.actors[mdef];
        if self.attack.vis && d.mon.mcansee && self.canspotmon(d) {
            let archon = self.mdat(mdef).is_some_and(|p| p.id == Some(Pm::ARCHON));
            let by = (archon && self.canseemon(d)).then(|| self.monster_view(magr));
            let view = self.monster_view(mdef);
            say(
                events,
                &Messages::mon_is_blinded(&view, by.as_ref(), self.locale),
            );
        }
        let rnd_tmp = self.d(u32::from(mattk.n), u32::from(mattk.d));
        let m = &mut self.arena.actors[mdef].mon;
        m.mblinded = (rnd_tmp + u32::from(m.mblinded)).min(127) as u8;
        m.mcansee = false;
        m.mstrategy &= !STRAT_WAITFORU;
    }

    /// C `&mons[PM_GREEN_SLIME]`, as `newcham` takes it.
    fn green_slime(&self) -> Option<usize> {
        let mut all = self.ruleset.monsters.iter();
        all.position(|d| d.id == Some(Pm::GREEN_SLIME))
    }

    /// mhitm_ad_slim's uhitm branch, not negated.
    // C: uhitm.c mhitm_ad_slim
    pub(crate) fn slim_by_hero(
        &mut self,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if self.rn2(4) != 0 || self.mdat(mdef).is_some_and(slimeproof) {
            return;
        }
        if !self.munslime(mdef, true, events) && !self.deadmonster(mdef) {
            // this assumes newcham() won't fail
            let view = self.monster_view(mdef);
            say(events, &Messages::you_turn_into_slime(&view, self.locale));
            let to = self.green_slime();
            let _ = self.newcham(mdef, to, NO_NC_FLAGS, self.attack.mon_moving, events);
        }
        if self.deadmonster(mdef) {
            mhm.hitflags = MAttk::DEF_DIED; // skip death message
            mhm.done = true;
            return;
        }
        mhm.damage = 0;
    }

    /// mhitm_ad_slim's mhitu branch.
    // C: uhitm.c mhitm_ad_slim
    pub(crate) fn slim_hits_hero(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        negated: bool,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let slot = self.mattk_slot(magr, mattk);
        self.hitmsg(magr, mattk, slot, events);
        if negated {
            if !self.arena.actors[magr].is_cancelled {
                say(events, Messages::slime_touch(0, self.locale));
            }
            return;
        }
        let pd = self.youmonst_data();
        let line = if pd.is_some_and(flaming) {
            1
        } else if self.unchanging()
            || pd.is_some_and(|d| noncorporeal(d) || d.id == Some(Pm::GREEN_SLIME))
        {
            2
        } else if self.slimed_left() == 0 {
            3
        } else {
            4
        };
        say(events, Messages::slime_touch(line, self.locale));
        match line {
            1 | 2 => mhm.damage = 0,
            // not modelled: delayed_killer(SLIMED, KILLED_BY_AN, pmname): no
            // delayed killer is kept (reported)
            3 => self.make_slimed(10, None, events),
            _ => {}
        }
    }

    /// mhitm_ad_slim's mhitm branch, not negated.
    // C: uhitm.c mhitm_ad_slim
    pub(crate) fn slim_mhitm(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if self.rn2(4) != 0 || self.mdat(mdef).is_some_and(slimeproof) {
            return;
        }
        if !self.munslime(mdef, false, events) && !self.deadmonster(mdef) {
            let seen = self.attack.vis && self.canseemon(&self.arena.actors[mdef]);
            let flags = if seen { NC_SHOW_MSG } else { NO_NC_FLAGS };
            let to = self.green_slime();
            let _ = self.newcham(mdef, to, flags, self.attack.mon_moving, events);
            self.arena.actors[mdef].mon.mstrategy &= !STRAT_WAITFORU;
            mhm.hitflags = MAttk::HIT;
        }
        // munslime attempt could have been fatal
        if self.deadmonster(magr) {
            mhm.hitflags = mhm.hitflags | MAttk::AGR_DIED;
        }
        if self.deadmonster(mdef) {
            mhm.hitflags = mhm.hitflags | MAttk::DEF_DIED;
        }
        mhm.damage = 0;
    }

    /// "<Mon> staggers for a moment.", the verb by `stagger(pd, "stagger")`.
    // C: uhitm.c mhitm_ad_stun
    pub(crate) fn staggers_line(&self, mdef: ActorId) -> String {
        let g = self.mdat(mdef).map_or(Gait::Walks, gait);
        let verb = match self.locale {
            Locale::En => {
                nethacked_i18n::grammar::makeplural(&Messages::stagger(g, "stagger", Locale::En))
            }
            Locale::Uk => Messages::stagger(g, "хитається", Locale::Uk),
        };
        Messages::staggers_for_a_moment(&self.monster_view(mdef), &verb, self.locale)
    }

    /// mhitm_ad_stun's mhitu branch, with C `make_stunned((HStun &
    /// TIMEOUT) + damage, TRUE)`.
    // C: uhitm.c mhitm_ad_stun; potion.c make_stunned
    pub(crate) fn stun_hits_hero(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let slot = self.mattk_slot(magr, mattk);
        self.hitmsg(magr, mattk, slot, events);
        if self.arena.actors[magr].is_cancelled || self.rn2(4) != 0 {
            return;
        }
        let old = self.hero.afflictions.transient.stunned;
        let xtime = old.saturating_add(mhm.damage.max(0) as u32);
        self.make_stunned(xtime, true, events);
        mhm.damage /= 2;
    }

    /// C `make_stunned` (potion.c:107) of a stun that starts or goes on:
    /// "You stagger..." only when it starts. Its end (`!xtime && old`) is the
    /// timeout's (passive_afflictions.rs); no caller here passes 0.
    // C: potion.c make_stunned
    pub(crate) fn make_stunned(&mut self, xtime: u32, talk: bool, events: &mut Vec<GameEvent>) {
        let old = self.hero.afflictions.transient.stunned;
        if xtime > 0 && old == 0 && talk && !self.unaware() {
            // not modelled: u.usteed's "You wobble in the saddle." (riding, M7)
            let g = self.youmonst_data().map_or(Gait::Walks, gait);
            let verb = Messages::stagger(g, "stagger", Locale::En);
            say(events, &Messages::you_stagger(&verb, self.locale));
        }
        self.hero.afflictions.transient.stunned = xtime;
    }
}

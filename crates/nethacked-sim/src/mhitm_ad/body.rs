//! The handlers of C's `mhitm_ad_*` of card D2 (uhitm.c): poison, life
//! drain, stoning, sleep, paralysis, slowing, confusion, stunning,
//! blinding, sliming and Death's touch, each with C's three branches; and
//! mhitu.c `u_slow_down`. The longer branches are in `crate::afflict`.

use nethacked_arena::{ActorId, MSpeed};
use nethacked_data::mondata::is_undead;
use nethacked_data::{MonsterSpeciesId, Prop};
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{Locale, Messages};
use nethacked_types::{Attack, DamageType as D};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::makemon::STRAT_WAITFORU;
use crate::mhitm_ad::MhitmData;
use crate::monmove::lined::M_SEEN_SLEEP;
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
    /// C `mhitm_ad_drst(magr, mattk, mdef, mhm)`: poison, of Str, Dex or Con.
    // C: uhitm.c mhitm_ad_drst
    pub fn mhitm_ad_drst(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let negated = self.mhitm_mgc_atk_negated(magr, mdef, false, events);
        if magr == self.player_id {
            if !negated && self.rn2(8) == 0 {
                self.poison_by_hero(magr, mattk, mdef, mhm, events);
            }
        } else if mdef == self.player_id {
            let ptmp = match mattk.ad {
                D::DrainDex => crate::progress::A_DEX,
                D::DrainCon => crate::progress::A_CON,
                _ => crate::progress::A_STR,
            };
            let slot = self.mattk_slot(magr, mattk);
            self.hitmsg(magr, mattk, slot, events);
            if !negated && self.rn2(8) == 0 {
                // `poisoned` speaks English only (M5b)
                let view = self.monster_view(magr);
                let monnam = monnam_cap(&view, Locale::En);
                let subj = self.mon_poisons_subj(magr, mattk);
                let buf = format!("{} {subj}", s_suffix(&monnam));
                self.poisoned(&buf, ptmp, &view.name, events);
            }
        } else if !negated && self.rn2(8) == 0 {
            self.mhitm_really_poison(magr, mattk, mdef, mhm, events);
        }
    }

    /// C `mhitm_ad_drli(magr, mattk, mdef, mhm)`: life drain.
    // C: uhitm.c mhitm_ad_drli
    pub fn mhitm_ad_drli(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            self.drli_by_hero(mdef, mhm, events);
        } else if mdef == self.player_id {
            let slot = self.mattk_slot(magr, mattk);
            self.hitmsg(magr, mattk, slot, events);
            if self.rn2(3) == 0
                && !self.drain_resistance()
                && !self.mhitm_mgc_atk_negated(magr, mdef, true, events)
            {
                self.losexp(Some("life drainage"), events);
            }
        } else {
            self.drli_mhitm(magr, mattk, mdef, mhm, events);
        }
    }

    /// C `mhitm_ad_ston(magr, mattk, mdef, mhm)`: the cockatrice's touch.
    // C: uhitm.c mhitm_ad_ston
    pub fn mhitm_ad_ston(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            if !self.munstone(mdef, true, events) {
                // not modelled: minstapetrify(mdef, TRUE), not on card D2 (reported)
            }
            mhm.damage = 0;
        } else if mdef == self.player_id {
            self.ston_hits_hero(magr, mattk, mhm, events);
        } else if !self.arena.actors[magr].is_cancelled {
            self.do_stone_mon(magr, mattk, mdef, mhm, events);
        }
    }

    /// C `mhitm_ad_slee(magr, mattk, mdef, mhm)`: sleep.
    // C: uhitm.c mhitm_ad_slee
    pub fn mhitm_ad_slee(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let _ = mhm; // C: UNUSED
        if magr == self.player_id {
            if !self.arena.actors[mdef].mon.msleeping
                && !self.mhitm_mgc_atk_negated(magr, mdef, false, events)
                && {
                    let amt = self.rnd(10) as i32;
                    self.sleep_monst(mdef, amt, -1, events)
                }
            {
                if !self.blind() {
                    let view = self.monster_view(mdef);
                    say(events, &Messages::put_to_sleep_by_you(&view, self.locale));
                }
                self.slept_monst(mdef, events);
            }
        } else if mdef == self.player_id {
            self.slee_hits_hero(magr, mattk, events);
        } else if !self.arena.actors[mdef].mon.msleeping
            && {
                let amt = self.rnd(10) as i32;
                self.sleep_monst(mdef, amt, -1, events)
            }
            && {
                let amt = self.rnd(10) as i32;
                self.sleep_monst(mdef, amt, -1, events)
            }
        {
            if self.attack.vis && self.canspotmon(&self.arena.actors[mdef]) {
                let (d, a) = (self.monster_view(mdef), self.monster_view(magr));
                say(events, &Messages::mon_put_to_sleep_by(&d, &a, self.locale));
            }
            self.arena.actors[mdef].mon.mstrategy &= !STRAT_WAITFORU;
            self.slept_monst(mdef, events);
        }
    }

    /// mhitm_ad_slee's mhitu branch.
    // C: uhitm.c mhitm_ad_slee
    fn slee_hits_hero(&mut self, magr: ActorId, mattk: &Attack, events: &mut Vec<GameEvent>) {
        let slot = self.mattk_slot(magr, mattk);
        self.hitmsg(magr, mattk, slot, events);
        if self.hero_helpless()
            || self.rn2(5) != 0
            || self.mhitm_mgc_atk_negated(magr, self.player_id, true, events)
        {
            return;
        }
        if self.sleep_resistance() {
            self.monstseesu(M_SEEN_SLEEP);
            return;
        }
        self.monstunseesu(M_SEEN_SLEEP);
        let turns = self.rnd(10);
        self.fall_asleep(turns, true, events);
        if self.blind() {
            say(events, Messages::you_are_put_to_sleep(self.locale));
        } else {
            let who = self.mon_nam(&self.arena.actors[magr]);
            say(events, &Messages::put_to_sleep_by(&who, self.locale));
        }
    }

    /// C `mhitm_ad_plys(magr, mattk, mdef, mhm)`: paralysis.
    // C: uhitm.c mhitm_ad_plys
    pub fn mhitm_ad_plys(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            if self.rn2(3) == 0
                && mhm.damage < self.arena.actors[mdef].hp as i32
                && !self.mhitm_mgc_atk_negated(magr, mdef, true, events)
            {
                if !self.blind() {
                    let view = self.monster_view(mdef);
                    say(events, &Messages::frozen_by_you(&view, self.locale));
                }
                let amt = self.rnd(10) as i32;
                self.paralyze_monst(mdef, amt);
            }
        } else if mdef == self.player_id {
            self.plys_hits_hero(magr, mattk, events);
        } else if self.arena.actors[mdef].mon.mcanmove
            && self.rn2(3) == 0
            && !self.mhitm_mgc_atk_negated(magr, mdef, true, events)
        {
            if self.attack.vis && self.canspotmon(&self.arena.actors[mdef]) {
                let (d, a) = (self.monster_view(mdef), self.monster_view(magr));
                say(events, &Messages::mon_frozen_by(&d, &a, self.locale));
            }
            let amt = self.rnd(10) as i32;
            self.paralyze_monst(mdef, amt);
        }
    }

    /// mhitm_ad_plys's mhitu branch.
    // C: uhitm.c mhitm_ad_plys
    fn plys_hits_hero(&mut self, magr: ActorId, mattk: &Attack, events: &mut Vec<GameEvent>) {
        let slot = self.mattk_slot(magr, mattk);
        self.hitmsg(magr, mattk, slot, events);
        if self.hero_helpless()
            || self.rn2(3) != 0
            || self.mhitm_mgc_atk_negated(magr, self.player_id, true, events)
        {
            return;
        }
        if self.free_action() {
            say(events, Messages::momentarily_stiffen(self.locale));
            return;
        }
        let who = (!self.blind()).then(|| self.mon_nam(&self.arena.actors[magr]));
        say(events, &Messages::frozen_by(who.as_deref(), self.locale));
        let turns = self.rnd(10);
        // C nomovemsg You_can_move_again; not modelled:
        // dynamic_multi_reason(magr, "paralyzed"), no MultiReason for it
        self.nomul_wake(turns, true);
        self.exercise(Attr::Dex, false, events);
    }

    /// C `mhitm_ad_slow(magr, mattk, mdef, mhm)`: the speed goes.
    // C: uhitm.c mhitm_ad_slow
    pub fn mhitm_ad_slow(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let _ = mhm; // C: UNUSED
        let negated = self.mhitm_mgc_atk_negated(magr, mdef, false, events);
        if self.defended(mdef, D::Slow) {
            return;
        }
        if mdef == self.player_id && magr != self.player_id {
            let slot = self.mattk_slot(magr, mattk);
            self.hitmsg(magr, mattk, slot, events);
            let hfast = self.uprop(Prop::Fast).intrinsic != 0;
            if !negated && hfast && self.rn2(4) == 0 {
                self.u_slow_down(events);
            }
            return;
        }
        if negated || self.arena.actors[mdef].mon.mspeed == MSpeed::Slow {
            return;
        }
        let oldspeed = self.arena.actors[mdef].mon.mspeed;
        self.mon_adjust_speed(mdef, -1, None, events);
        let by_hero = magr == self.player_id;
        if !by_hero {
            self.arena.actors[mdef].mon.mstrategy &= !STRAT_WAITFORU;
        }
        let d = &self.arena.actors[mdef];
        let seen = match by_hero {
            true => self.canseemon(d),
            false => self.attack.vis && self.canspotmon(d),
        };
        if d.mon.mspeed != oldspeed && seen {
            let view = self.monster_view(mdef);
            say(events, &Messages::mon_slows_down(&view, self.locale));
        }
    }

    /// C `mhitm_ad_conf(magr, mattk, mdef, mhm)`: confusion.
    // C: uhitm.c mhitm_ad_conf
    pub fn mhitm_ad_conf(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let mcan = self.arena.actors[magr].is_cancelled;
        let mspec_used = self.arena.actors[magr].mspec_used;
        if magr == self.player_id {
            if !self.arena.actors[mdef].mon.mconf {
                if self.canseemon(&self.arena.actors[mdef]) {
                    let view = self.monster_view(mdef);
                    say(events, &Messages::mon_looks_confused(&view, self.locale));
                }
                self.arena.actors[mdef].mon.mconf = true;
            }
        } else if mdef == self.player_id {
            let slot = self.mattk_slot(magr, mattk);
            self.hitmsg(magr, mattk, slot, events);
            if !mcan && self.rn2(4) == 0 && mspec_used == 0 {
                let more = mhm.damage + self.rn2(6) as i32;
                let m = &mut self.arena.actors[magr];
                m.mspec_used = (i32::from(m.mspec_used) + more).clamp(0, 255) as u8;
                let t = &mut self.hero.afflictions.transient;
                say(
                    events,
                    Messages::getting_confused(t.confused > 0, self.locale),
                );
                // C make_confused(HConfusion + damage, FALSE): no line
                t.confused = t.confused.saturating_add(mhm.damage.max(0) as u32);
            }
            mhm.damage = 0;
        } else if !mcan && !self.arena.actors[mdef].mon.mconf && mspec_used == 0 {
            if self.attack.vis && self.canseemon(&self.arena.actors[mdef]) {
                let view = self.monster_view(mdef);
                say(events, &Messages::mon_looks_confused(&view, self.locale));
            }
            let m = &mut self.arena.actors[mdef].mon;
            m.mconf = true;
            m.mstrategy &= !STRAT_WAITFORU;
        }
    }

    /// C `mhitm_ad_stun(magr, mattk, mdef, mhm)`: stunning.
    // C: uhitm.c mhitm_ad_stun
    pub fn mhitm_ad_stun(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if mdef == self.player_id && magr != self.player_id {
            self.stun_hits_hero(magr, mattk, mhm, events);
            return;
        }
        let by_hero = magr == self.player_id;
        if !by_hero && self.arena.actors[magr].is_cancelled {
            return;
        }
        let seen = match by_hero {
            true => !self.blind(),
            false => self.canseemon(&self.arena.actors[mdef]),
        };
        if seen {
            let text = self.staggers_line(mdef);
            say(events, &text);
        }
        self.arena.actors[mdef].mon.mstun = true;
        self.mhitm_ad_phys(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_blnd(magr, mattk, mdef, mhm)`: blinding.
    // C: uhitm.c mhitm_ad_blnd
    pub fn mhitm_ad_blnd(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            if self.can_blnd(magr, mdef, mattk.at) {
                let d = &self.arena.actors[mdef];
                if !self.blind() && d.mon.mcansee {
                    let view = self.monster_view(mdef);
                    say(events, &Messages::mon_is_blinded(&view, None, self.locale));
                }
                let m = &mut self.arena.actors[mdef].mon;
                m.mcansee = false;
                m.mblinded = (mhm.damage + i32::from(m.mblinded)).clamp(0, 127) as u8;
            }
        } else if mdef == self.player_id {
            let rec = self.arena.actors[magr].clone();
            self.hero_ad_blnd(&rec, mattk.at, mhm.damage.max(0) as u32, events);
        } else {
            self.blnd_mhitm(magr, mattk, mdef, events);
        }
        mhm.damage = 0;
    }

    /// C `mhitm_ad_slim(magr, mattk, mdef, mhm)`: green slime.
    // C: uhitm.c mhitm_ad_slim
    pub fn mhitm_ad_slim(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let negated = self.mhitm_mgc_atk_negated(magr, mdef, false, events);
        if mdef == self.player_id && magr != self.player_id {
            self.slim_hits_hero(magr, mattk, negated, mhm, events);
        } else if negated {
            // physical damage only
        } else if magr == self.player_id {
            self.slim_by_hero(mdef, mhm, events);
        } else {
            self.slim_mhitm(magr, mdef, mhm, events);
        }
    }

    /// C `mhitm_ad_deth(magr, mattk, mdef, mhm)`: Death's touch.
    // C: uhitm.c mhitm_ad_deth
    pub fn mhitm_ad_deth(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr != self.player_id && mdef == self.player_id {
            self.deth_hits_hero(magr, mhm, events);
            return;
        }
        // C mhitm_deth, where the uhitm branch goes too
        if self.mdat(mdef).is_some_and(is_undead) && mhm.damage > 1 {
            mhm.damage = self.rnd((mhm.damage / 2) as u32) as i32;
        }
        // simulate Death's touch with drain life attack
        self.mhitm_ad_drli(magr, mattk, mdef, mhm, events);
    }
}

//! The longer branches of D2's handlers (C uhitm.c `mhitm_ad_drst`,
//! `mhitm_ad_drli`, `mhitm_ad_ston`, `mhitm_ad_blnd`, `mhitm_ad_slim`,
//! `mhitm_ad_stun`) and what they ask.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{
    flaming, haseyes, is_demon, is_undead, is_were, noncorporeal, nonliving, slimeproof,
};
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_data::Prop;
use nethacked_i18n::{CastLine, Gait, Locale, Messages};
use nethacked_types::{Attack, DamageType as D};

use crate::end::delayed::KILLED_BY_AN;
use crate::events::GameEvent;
use crate::makemon::STRAT_WAITFORU;
use crate::mdeath::{NC_SHOW_MSG, NO_NC_FLAGS, XKILL_NOMSG};
use crate::mhitm_ad::MhitmData;
use crate::mon_types::MAttk;
use crate::monmove::gait::gait;
use crate::monnam::mon_pmname;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `resists_drli(mon)`; the hero also resists as a lycanthrope.
    // C: mondata.c resists_drli
    pub(crate) fn resists_drli(&self, mon: ActorId) -> bool {
        let Some(ptr) = self.mdat(mon) else {
            return false;
        };
        let kind = is_undead(ptr) || is_demon(ptr) || is_were(ptr);
        // is_were() doesn't handle hero in human form
        let ulycn = mon == self.player_id && self.plight.ulycn.is_some();
        kind || ulycn
            || ptr.id == Some(Pm::DEATH)
            || self.is_vampshifter(mon)
            || self.defended(mon, D::DrainLife)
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
        if self.resists_elem(mdef, Prop::PoisonRes) {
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
        self.hitmsg(magr, mattk, None, events);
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
        let hears = self.rn2(10) == 0 || self.clock.new_moon();
        if hears && self.do_stone_u(magr, events) != 0 {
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
        self.hitmsg(magr, mattk, None, events);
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
            3 => {
                self.make_slimed(10, None, events);
                let kname = mon_pmname(self.mdat(magr), &self.arena.actors[magr]);
                self.delayed_killer(Prop::Slimed, KILLED_BY_AN, Some(&kname));
            }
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
        self.hitmsg(magr, mattk, None, events);
        if self.arena.actors[magr].is_cancelled || self.rn2(4) != 0 {
            return;
        }
        let old = self.hero.afflictions.transient.stunned;
        let xtime = old.saturating_add(mhm.damage.max(0) as u32);
        self.make_stunned(xtime, true, events);
        mhm.damage /= 2;
    }

    /// C `make_confused(xtime, talk)` (potion.c:89): the confusion's
    /// timeout, "You feel less confused now." when it ends.
    // C: potion.c make_confused
    pub fn make_confused(&mut self, xtime: u32, talk: bool, events: &mut Vec<GameEvent>) {
        let old = self.hero.afflictions.transient.confused;
        let talk = talk && !self.unaware();
        if xtime == 0 && old != 0 && talk {
            say(
                events,
                Messages::less_confused_now(self.hallucination(), self.locale),
            );
        }
        self.hero.afflictions.transient.confused = xtime;
    }

    /// C `make_hallucinated(xtime, talk, 0L)` (potion.c:369): the timeout of
    /// hallucination and whether it changed what the hero sees, with C's
    /// line when `talk`; the worn mask is `make_hallucinated_worn`
    /// (wear/body.rs).
    // C: potion.c make_hallucinated
    pub fn make_hallucinated(
        &mut self,
        xtime: u32,
        talk: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let old = self.hero.afflictions.transient.hallucinating;
        let talk = talk && !self.unaware();
        let resists = self.uprop(Prop::HallucRes).extrinsic != 0;
        let changed = !resists && ((old != 0) != (xtime != 0));
        self.hero.afflictions.transient.hallucinating = xtime;
        // clearing temporary hallucination without toggling vision
        if !changed && xtime == 0 && old != 0 && talk {
            let eyeless = !self.youmonst_data().is_none_or(haseyes);
            let line = match (eyeless, self.blind()) {
                (true, _) => Messages::strange_feeling(self.hallucination(), self.locale),
                (_, true) => Messages::blinded_timeout(false, true, self.locale), // "itch"
                (..) => Messages::vision_flattens(self.locale),                   // Grayswandir
            };
            say(events, line);
        }
        if changed {
            // in case we're mimicking an orange, or gold
            if !self.hallucination() {
                self.eatmupdate();
            }
            if !self.plight.uswallow {
                self.see_monsters(events);
            }
            if talk {
                let line = Messages::halluc_toggled(xtime != 0, self.blind(), self.locale);
                say(events, line);
            }
        }
        changed
    }

    /// C `make_blinded(xtime, talk)` (potion.c:261): the blindness timeout,
    /// probed ahead for what would override it, and its lines.
    // C: potion.c make_blinded
    pub fn make_blinded(&mut self, xtime: u32, talk: bool, events: &mut Vec<GameEvent>) {
        let old = self.hero.afflictions.transient.blinded;
        // we probe ahead in case the Eyes of the Overworld are or will be
        // overriding blindness
        let u_could_see = !self.blind();
        self.hero.afflictions.transient.blinded = u32::from(xtime != 0);
        let can_see_now = !self.blind();
        self.hero.afflictions.transient.blinded = old;
        let talk = talk && !self.unaware();
        if talk {
            self.make_blinded_line(old, xtime, (u_could_see, can_see_now), events);
        }
        // before the hero goes blind, set the ball and chain variables
        if u_could_see && !can_see_now && self.punished() {
            self.set_bc(false);
        }
        self.hero.afflictions.transient.blinded = xtime;
        if u_could_see != can_see_now {
            self.toggle_blindness(events);
        }
    }

    /// make_blinded's lines (potion.c:276-327).
    fn make_blinded_line(
        &mut self,
        old: u32,
        xtime: u32,
        (u_could_see, can_see_now): (bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let (hallu, locale) = (self.hallucination(), self.locale);
        // not modelled: PermaBlind, the blind option, and a form without
        // eyes or with one (polymorph, M7)
        let eyeless = !self.youmonst_data().is_none_or(haseyes);
        let feeling = |w: &Self, twitch: bool| {
            if eyeless {
                Messages::strange_feeling(hallu, locale)
            } else if w.blindfolded() && twitch {
                Messages::cast_line(CastLine::EyesTwitch, locale)
            } else if w.blindfolded() {
                Messages::blinded_timeout(false, hallu, locale) // "itch"
            } else {
                // Eyes of the Overworld
                Messages::vision_for_a_moment(twitch, hallu, locale)
            }
        };
        if can_see_now && !u_could_see {
            // regaining sight
            say(events, Messages::blinded_timeout(true, hallu, locale));
        } else if old != 0 && xtime == 0 {
            // clearing temporary blindness without toggling blindness
            say(events, feeling(self, false));
        }
        if u_could_see && !can_see_now {
            // losing sight
            say(events, Messages::darkness_falls(hallu, locale));
        } else if old == 0 && xtime != 0 {
            // setting temporary blindness without toggling blindness
            say(events, feeling(self, true));
        }
    }

    /// C `make_stunned` (potion.c:107): "You feel a bit steadier now." when
    /// the stun ends, "You stagger..." when it starts.
    // C: potion.c make_stunned
    pub(crate) fn make_stunned(&mut self, xtime: u32, talk: bool, events: &mut Vec<GameEvent>) {
        let old = self.stunned();
        let talk = talk && !self.unaware();
        if xtime == 0 && old && talk {
            say(
                events,
                Messages::steadier_now(self.hallucination(), self.locale),
            );
        }
        if xtime > 0 && !old && talk {
            // not modelled: u.usteed's "You wobble in the saddle." (riding, M7)
            let g = self.youmonst_data().map_or(Gait::Walks, gait);
            let verb = Messages::stagger(g, "stagger", Locale::En);
            say(events, &Messages::you_stagger(&verb, self.locale));
        }
        self.hero.afflictions.transient.stunned = xtime;
    }
}

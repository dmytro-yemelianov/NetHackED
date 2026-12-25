//! Stoning, sliming, sickness, sleep and paralysis (C potion.c, timeout.c,
//! mon.c, mhitm.c, uhitm.c). X1 wrote the seams; D2 filled them.

mod branches;
mod healup;
mod stone;
mod timers;

pub(crate) use timers::{SICK_ALL, SICK_NONVOMITABLE, SICK_VOMITABLE};

use nethacked_arena::{ActorId, MApType};
use nethacked_data::mondata::type_is_pname;
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_i18n::grammar::the;
use nethacked_i18n::Messages;
use nethacked_types::{Attack, DamageType as D};

pub(crate) use crate::end::delayed::{KILLED_BY, KILLED_BY_AN};
use crate::events::GameEvent;
use crate::makemon::STRAT_WAITFORU;
use crate::mhitm_ad::MhitmData;
use crate::monnam::mon_pmname;
use crate::world::{say, SimulationWorld};

/// C `TELL` (hack.h:45): `resist` says what it does.
pub(crate) const TELL: i32 = 1;

/// C `NOTELL` (hack.h): `resist` says nothing.
pub(crate) const NOTELL: i32 = 0;

impl SimulationWorld {
    /// C `sleep_monst(mon, amt, how)`: a sleep attack puts `mon` to sleep
    /// for `amt` turns (0 or less: until woken) unless it resists; `how` is
    /// the object class of `resist`, or negative for none. True when it slept.
    // C: mhitm.c sleep_monst
    pub fn sleep_monst(
        &mut self,
        mon: ActorId,
        amt: i32,
        how: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let m = &self.arena.actors[mon];
        let mimic = self.mdat(mon).is_some_and(|d| d.glyph == 'm');
        let posing = matches!(m.mon.m_ap_type, MApType::Furniture | MApType::Object);
        if how >= 0 && !m.mon.msleeping && m.mon.mfrozen == 0 && mimic && posing {
            self.seemimic(mon, events);
        }
        if self.resists_elem(mon, Prop::SleepRes)
            || self.defended(mon, D::Sleep)
            || (how >= 0 && self.resist(mon, how, 0, NOTELL, events))
        {
            // not modelled: shieldeff (display)
        } else if self.arena.actors[mon].mon.mcanmove {
            self.finish_meating(mon);
            let m = &mut self.arena.actors[mon].mon;
            let amt = amt + i32::from(m.mfrozen);
            if amt > 0 {
                m.mcanmove = false;
                m.mfrozen = amt.min(127) as u8;
            } else {
                m.msleeping = true;
            }
            return true;
        }
        false
    }

    /// C `paralyze_monst(mon, amt)`: `mon` cannot move for `amt` turns.
    // C: mhitm.c paralyze_monst
    pub fn paralyze_monst(&mut self, mon: ActorId, amt: i32) {
        let m = &mut self.arena.actors[mon].mon;
        m.mcanmove = false;
        m.mfrozen = amt.clamp(0, 127) as u8;
        m.meating = 0; // terminate any meal-in-progress
        m.mstrategy &= !STRAT_WAITFORU;
    }

    /// C `make_stoned(time, msg, killedby, killer)`: petrification starts,
    /// or with 0 stops; `msg` is said when it does either.
    // C: potion.c make_stoned
    pub fn make_stoned(
        &mut self,
        time: i64,
        msg: Option<&str>,
        killedby: i32,
        killer: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) {
        let old = self.stoned_left();
        self.set_body_timer(Prop::Stoned, time);
        if (time != 0) ^ (old != 0) {
            // not modelled: disp.botl (the frontends draw the status each turn)
            if let Some(msg) = msg {
                say(events, msg);
            }
        }
        if self.stoned_left() == 0 {
            self.dealloc_killer(Prop::Stoned);
        } else if old == 0 {
            self.delayed_killer(Prop::Stoned, killedby, killer);
        }
    }

    /// C `make_slimed(time, msg)`: sliming starts or stops.
    // C: potion.c make_slimed
    pub fn make_slimed(&mut self, time: i64, msg: Option<&str>, events: &mut Vec<GameEvent>) {
        let old = self.slimed_left();
        self.set_body_timer(Prop::Slimed, time);
        if (time != 0) ^ (old != 0) {
            if let Some(msg) = msg {
                say(events, msg);
            }
        }
        if self.slimed_left() == 0 {
            self.dealloc_killer(Prop::Slimed);
            // fake appearance is set late in turn-to-slime countdown
            let look = self.arena.actors[self.player_id].mon.mappearance;
            if self.u_ap_type() == MApType::Monster && look == u32::from(M::GREEN_SLIME.0) {
                self.hero_stops_posing();
            }
        }
    }

    /// C `make_sick(time, cause, talk, kind)`: the hero falls ill, or the
    /// illness of `kind` is cured (`time` 0).
    // C: potion.c make_sick
    pub fn make_sick(
        &mut self,
        time: i64,
        cause: Option<&str>,
        talk: bool,
        kind: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let old = i64::from(self.uprop(Prop::Sick).intrinsic);
        let usick = i32::from(self.plight.usick_type);
        if time > 0 {
            if self.sick_resistance() {
                return;
            }
            if old == 0 {
                say(events, Messages::sick_line(0, self.locale));
            } else if talk {
                let much = time <= old / 2;
                say(
                    events,
                    Messages::sick_line(if much { 1 } else { 2 }, self.locale),
                );
            }
            self.set_itimeout(Prop::Sick, time);
            self.plight.usick_type = (usick | kind) as u8;
        } else if old != 0 && kind & usick != 0 {
            self.plight.usick_type = (usick & !kind) as u8;
            if self.plight.usick_type != 0 {
                if talk {
                    say(events, Messages::sick_line(3, self.locale));
                }
                self.set_itimeout(Prop::Sick, old * 2); // C: "approximation"
            } else {
                if talk {
                    say(events, Messages::sick_line(4, self.locale));
                }
                self.hero_props.get_mut(Prop::Sick).intrinsic = 0;
            }
        }
        if self.uprop(Prop::Sick).intrinsic != 0 {
            self.exercise(crate::attributes::Attr::Con, false, events);
            // only approximate, says C: when a cure of food poisoning leaves
            // a fatal illness, the killer that is there stays
            if time != 0 || old == 0 || self.find_delayed_killer(Prop::Sick).is_none() {
                // not modelled: KILLED_BY for the cause "#wizintrinsic" (M8)
                self.delayed_killer(Prop::Sick, KILLED_BY_AN, cause);
            }
        } else {
            self.dealloc_killer(Prop::Sick);
        }
    }

    /// C `burn_away_slime()`: fire burns the slime off.
    // C: timeout.c burn_away_slime
    pub fn burn_away_slime(&mut self, events: &mut Vec<GameEvent>) {
        if self.slimed_left() != 0 {
            let msg = Messages::slime_burned_away(self.locale);
            self.make_slimed(0, Some(msg), events);
        }
    }

    /// C `monstone(mon)`: the monster dies as a statue that holds its pack,
    /// or, a tiny one, half the time as a rock.
    // C: mon.c monstone
    pub fn monstone(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.monstone_port(mon, events);
    }

    /// C `do_stone_u(mon)`: unless the hero is stoning or resists, five
    /// turns of petrification start. 1 when they did.
    // C: uhitm.c do_stone_u
    pub fn do_stone_u(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        if self.stoned_left() != 0 || self.stone_resistance() || self.stone_golem_instead(events) {
            return 0;
        }
        let mut kformat = KILLED_BY_AN;
        let mut kname = mon_pmname(self.mdat(mon), &self.arena.actors[mon]);
        if let Some(d) = self.mdat(mon).filter(|d| d.is_unique) {
            if !type_is_pname(d) {
                kname = the(&kname);
            }
            kformat = KILLED_BY;
        }
        self.make_stoned(5, None, kformat, Some(&kname), events);
        1
    }

    /// C `do_stone_mon(magr, mattk, mdef, mhm)`: a monster's stoning touch
    /// on another.
    // C: uhitm.c do_stone_mon
    pub fn do_stone_mon(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.do_stone_mon_port(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_really_poison(magr, mattk, mdef, mhm)`: one monster's
    /// poison takes another.
    // C: uhitm.c mhitm_really_poison
    pub fn mhitm_really_poison(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let (a, d) = (&self.arena.actors[magr], &self.arena.actors[mdef]);
        let (spot_a, spot_d) = (self.canspotmon(a), self.canspotmon(d));
        let vis = self.attack.vis;
        if vis && spot_a {
            let subj = self.mon_poisons_subj(magr, mattk);
            let text = Messages::mon_attack_poisoned(&self.monster_view(magr), subj, self.locale);
            say(events, &text);
        }
        if self.resists_elem(mdef, Prop::PoisonRes) {
            if vis && spot_d && spot_a {
                let text = Messages::poison_doesnt_affect(&self.monster_view(mdef), self.locale);
                say(events, &text);
            }
        } else {
            mhm.damage += self.rn1(10, 6);
            let mhp = self.arena.actors[mdef].hp as i32;
            if mhm.damage >= mhp && vis && spot_d {
                say(events, Messages::poison_was_deadly(false, self.locale));
            }
        }
    }
}

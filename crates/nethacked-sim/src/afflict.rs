//! Stoning, sliming, sickness, sleep and paralysis (C potion.c, timeout.c,
//! mon.c, mhitm.c, uhitm.c). X1 wrote the seams; D2 filled them.

mod branches;
mod stone;
mod timers;

pub(crate) use timers::{SICK_ALL, SICK_NONVOMITABLE};

use nethacked_arena::{ActorId, MApType};
use nethacked_data::Prop;
use nethacked_i18n::Messages;
use nethacked_types::{Attack, DamageType as D};

use crate::events::GameEvent;
use crate::makemon::STRAT_WAITFORU;
use crate::mhitm_ad::MhitmData;
use crate::world::{say, SimulationWorld};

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
        if self.mon_resists_elem(mon, Prop::SleepRes)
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
        _killedby: i32,
        _killer: Option<&str>,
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
        // not modelled: delayed_killer(STONED, killedby, killer) and
        // dealloc_killer: the engine keeps no delayed killer (a state field,
        // reported), so the end takes C's default "killed by petrification"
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
        // not modelled: dealloc_killer (no delayed killer), and the green
        // slime the hero looks like late in the countdown (display, M8)
    }

    /// C `make_sick(time, cause, talk, kind)`: the hero falls ill, or the
    /// illness of `kind` is cured (`time` 0).
    // C: potion.c make_sick
    pub fn make_sick(
        &mut self,
        time: i64,
        _cause: Option<&str>,
        talk: bool,
        kind: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let old = i64::from(self.uprop(Prop::Sick).intrinsic);
        let usick = i32::from(self.plight.usick_type);
        if time > 0 {
            if self.h_or_e(Prop::SickRes) {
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
            // not modelled: delayed_killer(SICK, kpfx, cause): no delayed
            // killer; the end takes C's default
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

    /// C `mon_to_stone(mon)`: a golem becomes a stone golem. X1's seam has
    /// no `events`, so its three lines are lost here; D2's callers use
    /// [`Self::mon_to_stone_with`]. True when the golem changed.
    // C: mon.c mon_to_stone
    pub fn mon_to_stone(&mut self, mon: ActorId) -> bool {
        self.mon_to_stone_with(mon, &mut Vec::new())
    }

    /// C `do_stone_u(mon)`: unless the hero is stoning or resists, five
    /// turns of petrification start. 1 when they did.
    // C: uhitm.c do_stone_u
    pub fn do_stone_u(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        // not modelled: poly_when_stoned(youmonst.data) && polymon(PM_STONE_GOLEM) (M7)
        if self.stoned_left() != 0 || self.stone_resistance() {
            return 0;
        }
        // not modelled: kformat and kname, pmname or the() of a unique: no
        // delayed killer is kept (reported)
        let _ = mon;
        self.make_stoned(5, None, 0, None, events);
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
        if self.mon_resists_elem(mdef, Prop::PoisonRes) {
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

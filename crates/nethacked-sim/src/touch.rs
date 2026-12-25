//! Touches that change the defender (C mhitm.c `mon_poly`, teleport.c
//! `u_teleport_mon`, mhitu.c `diseasemu`); sit.c `attrcurse`, eat.c
//! `eat_brains`, spell.c `losespells` and weapon.c `drain_weapon_skill` are
//! in the modules. X1 wrote the seams; G2 fills them.

mod amnesia;
mod attrcurse;
mod brains;

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_data::{mondata, Prop};
use nethacked_dungeon::room::rtype::TEMPLE;
use nethacked_i18n::monnam::{
    monnam_cap, x_monnam, Article, SUPPRESS_INVISIBLE, SUPPRESS_IT, SUPPRESS_NAME,
};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DamageType};

use crate::afflict::{SICK_NONVOMITABLE, TELL};
use crate::events::GameEvent;
use crate::makemon::STRAT_WAITFORU;
use crate::mdeath::{KilledHow, NO_NC_FLAGS, XKILL_GIVEMSG, XKILL_NOCORPSE};
use crate::mtravel::RLOC_MSG;
use crate::polyself::POLY_NOFLAGS;
use crate::world::{say, SimulationWorld};

/// C `WAND_CLASS` (defsym.h:478), `resist`'s argument.
const WAND_CLASS: i32 = 11;

impl SimulationWorld {
    /// C `mon_poly(magr, mdef, dmg)`: a genetic engineer's touch. The hero
    /// resists with magic resistance or Unchanging; a monster with magic
    /// resistance or `resist`, may suffer system shock, else changes form
    /// and the attacker may teleport away. Returns the damage left.
    // C: mhitm.c mon_poly
    pub fn mon_poly(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        dmg: i32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let oldform = self.form_of(mdef);
        let dmg = if mdef == self.player_id {
            self.hero_poly(dmg, events)
        } else {
            self.mon_poly_mon(magr, mdef, dmg, events)
        };
        // when a transformation has happened, can't attack again for poly
        // effect during next turn or two; not enforced for poly'd hero
        if self.form_of(mdef) != oldform && magr != self.player_id {
            let n = self.rnd(2) as u8;
            let m = &mut self.arena.actors[magr];
            m.mspec_used = m.mspec_used.saturating_add(n);
        }
        dmg
    }

    /// C `mdef->data` as a species: the hero's form or the monster's.
    pub(crate) fn form_of(&self, mon: ActorId) -> Option<usize> {
        if mon == self.player_id {
            return self
                .youmonst_data()
                .and_then(|d| d.id)
                .map(|i| usize::from(i.0));
        }
        self.monsndx(mon)
    }

    /// mhitm.c:1128-1146: the hero's side of `mon_poly`.
    fn hero_poly(&mut self, dmg: i32, events: &mut Vec<GameEvent>) -> i32 {
        if self.antimagic() {
            // not modelled: shieldeff(u.ux, u.uy), a display effect (M8)
            return dmg;
        } else if self.unchanging() {
            return dmg; // just take a little damage
        }
        // system shock might take place in polyself()
        let umonnum = self.form_of(self.player_id);
        let line = match self.plight.ulycn {
            None => 0,
            Some(lycn) if umonnum != Some(lycn) => 1,
            Some(_) => 2,
        };
        say(events, Messages::hero_metamorphosis(line, self.locale));
        match line {
            0 => self.polyself(POLY_NOFLAGS, events),
            1 => self.you_were(events),
            _ => self.you_unwere(false, events),
        }
        0
    }

    /// mhitm.c:1147-1200: a monster's side of `mon_poly`.
    fn mon_poly_mon(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mut dmg: i32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let before = monnam_cap(&self.monster_view(mdef), self.locale);
        let vis = self.attack.vis;
        if self.resists_magm(mdef) {
            // Magic resistance
            if vis {
                self.shieldeff_mon(mdef, events);
            }
        } else if self.resist(mdef, WAND_CLASS, 0, TELL, events) {
            // general resistance to magic...
        } else if self.rn2(25) == 0 && self.system_shock_prone(mdef) {
            if vis {
                say(events, &Messages::mon_shudders(&before, self.locale));
            }
            let m = &mut self.arena.actors[mdef];
            dmg += (m.max_hp as i32 + 1) / 2;
            m.hp = (m.hp as i32 - dmg).max(0) as u32;
            dmg = 0;
            if self.arena.actors[mdef].hp == 0 {
                if magr == self.player_id {
                    self.xkilled(mdef, XKILL_GIVEMSG | XKILL_NOCORPSE, events);
                } else {
                    let how = KilledHow::Attack(DamageType::RandomBreath);
                    self.monkilled(mdef, Some(""), how, events);
                }
            }
        } else if self.newcham(mdef, None, NO_NC_FLAGS, magr != self.player_id, events) {
            if vis {
                self.metamorphosis_line(magr, mdef, &before, events);
            }
            dmg = 0;
            self.poly_attacker_leaves(magr, events);
        } else if vis {
            // flags.verbose, which is on
            say(events, Messages::nothing_happens(self.locale));
        }
        dmg
    }

    /// mhitm.c:1156-1157: `mdef->cham == NON_PM` and cancelled or a
    /// shapeshifter's form.
    fn system_shock_prone(&self, mdef: ActorId) -> bool {
        let m = &self.arena.actors[mdef];
        let shifter = self
            .monsndx(mdef)
            .and_then(|i| self.pm_to_cham(i))
            .is_some();
        m.mon.cham.is_none() && (m.is_cancelled || shifter)
    }

    /// mhitm.c:1171-1188: "<Before> undergoes a freakish metamorphosis and
    /// turns into <a new form>.", or without the new form when unseen.
    fn metamorphosis_line(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        before: &str,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        // either seen or adjacent
        let was_seen = !before.eq_ignore_ascii_case("It");
        let verbosely = true; // C flags.verbose || !was_seen; flags.verbose is on
        if self.canspotmon(&self.arena.actors[mdef]) {
            let suppress = SUPPRESS_NAME | SUPPRESS_IT | SUPPRESS_INVISIBLE;
            let view = self.monster_view(mdef);
            let new = x_monnam(&view, Article::A, None, suppress, false, loc);
            let line = Messages::mon_metamorphosis(before, Some(&new), (verbosely, was_seen), loc);
            say(events, &line);
        } else if was_seen || magr == self.player_id {
            let line = Messages::mon_metamorphosis(before, None, (verbosely, was_seen), loc);
            say(events, &line);
        }
    }

    /// mhitm.c:1190-1195: a teleporting attacker leaves after a change.
    fn poly_attacker_leaves(&mut self, magr: ActorId, events: &mut Vec<GameEvent>) {
        let rules = Arc::clone(&self.ruleset);
        let pa = if magr == self.player_id {
            self.youmonst_data().cloned()
        } else {
            rules.monster_for_actor(&self.arena.actors[magr]).cloned()
        };
        if !pa.as_ref().is_some_and(mondata::can_teleport) {
            return;
        }
        if magr == self.player_id {
            self.tele(events);
        } else if !self.tele_restrict(magr, events) {
            self.rloc(magr, RLOC_MSG, events);
        }
    }

    /// C `u_teleport_mon(mon, give_feedback)`: the hero teleports `mon`
    /// (her touch, wand or spell). A priest in his temple resists; an
    /// engulfer on a no-teleport level lets her out; a Rider or a monster
    /// with teleport control lands next to her 12 times in 13.
    // C: teleport.c u_teleport_mon
    pub fn u_teleport_mon(
        &mut self,
        mon: ActorId,
        give_feedback: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        if self.stasis_holds() {
            if give_feedback {
                let who = self.mon_nam(&self.arena.actors[mon]);
                say(events, &Messages::teleport_mon_fails(0, &who, loc));
            }
            return false;
        }
        let rules = Arc::clone(&self.ruleset);
        let Some(pm) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return false;
        };
        let m = &self.arena.actors[mon];
        if m.mon.ispriest && !self.in_rooms(m.coord, TEMPLE).is_empty() {
            if give_feedback {
                let who = monnam_cap(&self.monster_view(mon), loc);
                say(events, &Messages::teleport_mon_fails(1, &who, loc));
            }
            return false;
        // C noteleport_level (teleport.c:30), as makemon/rnd_items.rs has it
        } else if self.engulfing_u(mon) && self.level.no_teleport && !mondata::is_covetous(pm) {
            if give_feedback {
                let who = self.mon_nam(&self.arena.actors[mon]);
                say(events, &Messages::teleport_mon_fails(2, &who, loc));
            }
            self.unstuck(mon, events);
            if !self.rloc(mon, RLOC_MSG, events) {
                self.m_into_limbo(mon, events);
            }
        } else if (mondata::is_rider(pm) || mondata::control_teleport(pm)) && self.rn2(13) != 0 {
            let at = self.u_coord();
            match self.enexto(at, pm) {
                Some(cc) => self.rloc_to(mon, cc, events),
                None => return self.rloc(mon, RLOC_MSG, events),
            }
        } else if !self.rloc(mon, RLOC_MSG, events) {
            return false;
        }
        true
    }

    /// The hero's square, C `u.ux, u.uy`.
    fn u_coord(&self) -> Coord {
        self.arena.actors[self.player_id].coord
    }

    /// C `diseasemu(mdat)`: unless the hero resists sickness, she falls
    /// ill with the monster's name as the cause. Returns whether she did.
    // C: mhitu.c diseasemu
    pub fn diseasemu(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        // C Sick_resistance (defended)
        if self.sick_resistance() {
            say(events, Messages::slight_illness(self.locale));
            return false;
        }
        let sick = i64::from(self.uprop(Prop::Sick).intrinsic);
        let time = if sick != 0 {
            sick / 3 + 1
        } else {
            let con = self.hero_attr(crate::progress::A_CON) as u32;
            i64::from(self.rn1(con, 20))
        };
        // mdat->pmnames[NEUTRAL]
        let rules = Arc::clone(&self.ruleset);
        let name = rules
            .monster_for_actor(&self.arena.actors[mon])
            .map(|d| d.name.clone());
        self.make_sick(time, name.as_deref(), true, SICK_NONVOMITABLE, events);
        true
    }

    /// C `mdef->mstrategy &= ~STRAT_WAITFORU`.
    pub(crate) fn stop_waiting(&mut self, mon: ActorId) {
        self.arena.actors[mon].mon.mstrategy &= !STRAT_WAITFORU;
    }
}

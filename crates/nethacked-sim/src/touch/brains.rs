//! C eat.c `eat_brains`: a mind flayer's tentacles reach the brain.

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_data::{mondata, Prop};
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::Messages;

use crate::end::{delayed::KILLED_BY_AN, EndHow, Killer};
use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::progress::A_INT;
use crate::world::{say, SimulationWorld};
use crate::Attr;
use nethacked_data::roles::race_stats;

impl SimulationWorld {
    /// C `eat_brains(magr, mdef, visflag, dmg_p)`: the brain of `mdef` is
    /// eaten unless it has none to hurt (noncorporeal) or does not notice
    /// (mindless); Medusa's petrifies the eater, a Rider's kills it. A
    /// monster's meal adds `rnd(10)` to `*dmg_p`. Returns C's `M_ATTK_*`.
    // C: eat.c eat_brains
    pub(crate) fn eat_brains(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        visflag: bool,
        dmg_p: Option<&mut i32>,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let rules = Arc::clone(&self.ruleset);
        let pd = match mdef == self.player_id {
            true => self.youmonst_data().cloned(),
            false => rules.monster_for_actor(&self.arena.actors[mdef]).cloned(),
        };
        let Some(pd) = pd else { return MAttk::MISS };
        let xtra_dmg = self.rnd(10) as i32;
        // previous tentacle attack might have triggered fatal passive
        // counterattack [callers ought to be updated to avoid this situation]
        if magr != self.player_id && self.arena.actors[magr].hp == 0 {
            return MAttk::AGR_DIED;
        }
        if mondata::noncorporeal(&pd) {
            if visflag {
                let whose = self.brain_owner(mdef);
                say(
                    events,
                    &Messages::brain_line(whose.as_deref(), 0, self.locale),
                );
            }
            return MAttk::MISS; // side-effects can't occur
        }
        self.brain_eaten_line(magr, mdef, visflag, events);
        if mondata::flesh_petrifies(&pd) {
            if let Some(r) = self.eats_petrifying_brain(magr, &pd, visflag, events) {
                return r;
            }
        }
        let (result, give_nutrit) = if magr == self.player_id {
            self.hero_eats_brain(mdef, &pd, xtra_dmg, dmg_p, events)
        } else if mdef == self.player_id {
            self.brain_of_hero_eaten(events);
            (MAttk::HIT, true)
        } else {
            self.mon_eats_brain(magr, mdef, &pd, (xtra_dmg, visflag), dmg_p, events)
        };
        let m = &self.arena.actors[magr];
        if give_nutrit && magr != self.player_id && m.tameness > 0 && !m.mon.isminion {
            let more = i64::from(self.rnd(60));
            let m = &mut self.arena.actors[magr];
            if let Some(edog) = m.mon.edog.as_mut() {
                edog.hungrytime += more;
            }
            m.mon.mconf = false;
        }
        result
    }

    /// "Your" or C's `s_suffix(Monnam(mdef))`.
    fn brain_owner(&self, mdef: ActorId) -> Option<String> {
        (mdef != self.player_id)
            .then(|| s_suffix(&monnam_cap(&self.monster_view(mdef), self.locale)))
    }

    /// eat.c:624-631: "You eat <its> brain!", "Your brain is eaten!" or
    /// "<Its> brain is eaten!".
    fn brain_eaten_line(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        vis: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        if magr == self.player_id {
            let whose = s_suffix(&self.mon_nam(&self.arena.actors[mdef]));
            say(events, &Messages::you_eat_brain(&whose, loc));
        } else if mdef == self.player_id {
            say(events, &Messages::brain_line(None, 1, loc));
        } else if vis && self.canspotmon(&self.arena.actors[mdef]) {
            let whose = self.brain_owner(mdef);
            say(events, &Messages::brain_line(whose.as_deref(), 1, loc));
        }
    }

    /// eat.c:633-657: Medusa's brain petrifies the eater; `Some` ends the
    /// meal with C's result.
    fn eats_petrifying_brain(
        &mut self,
        magr: ActorId,
        pd: &nethacked_data::MonsterDef,
        visflag: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<MAttk> {
        if magr == self.player_id {
            // C Stoned; pmname(pd, Mgender(mdef)), a single name for Medusa
            if !self.stone_resistance() && self.hero.afflictions.petrification.is_none() {
                self.make_stoned(5, None, KILLED_BY_AN, Some(&pd.name), events);
            }
            return None;
        }
        // no need to check for poly_when_stoned or Stone_resistance;
        // mind flayers don't have those capabilities
        if visflag && self.canseemon(&self.arena.actors[magr]) {
            let view = self.monster_view(magr);
            say(events, &Messages::mon_turns_to_stone(&view, self.locale));
        }
        let tame = self.arena.actors[magr].tameness > 0;
        self.monstone(magr, events);
        if self.arena.actors[magr].hp > 0 {
            return Some(MAttk::MISS); // life-saved; don't continue eating the brains
        }
        if tame && !visflag {
            // parallels mhitm.c's brief_feeling
            say(events, Messages::brain_aside(0, self.locale));
        }
        Some(MAttk::AGR_DIED)
    }

    /// eat.c:659-693: a mind-flayer hero eats a brain. Returns C's result
    /// and `give_nutrit` (never for the hero).
    fn hero_eats_brain(
        &mut self,
        mdef: ActorId,
        pd: &nethacked_data::MonsterDef,
        xtra_dmg: i32,
        dmg_p: Option<&mut i32>,
        events: &mut Vec<GameEvent>,
    ) -> (MAttk, bool) {
        let loc = self.locale;
        let species = pd.id.and_then(|id| self.species_index(id));
        if let Some(pm) = species {
            self.eating_conducts(pm, events);
        }
        if mondata::mindless(pd) {
            // (cannibalism not possible here)
            let who = monnam_cap(&self.monster_view(mdef), loc);
            say(events, &Messages::doesnt_notice(&who, loc));
            return (MAttk::MISS, false); // no extra harm inflicted upon target
        } else if mondata::is_rider(pd) {
            say(events, Messages::brain_aside(1, loc));
            // pmname(pd, Mgender(mdef)): the Riders have a single name
            let killer = Killer::bare(format!("unwisely ate the brain of {}", pd.name));
            events.extend(self.end_game(EndHow::Died, killer));
            // life-saving needed to reach here
            self.exercise(Attr::Wis, false, events);
        } else {
            let n = self.rnd(30) as i32;
            self.more_hungry(-n, events); // cannot choke
            let i = A_INT;
            if self.progress.attr_base[i] < self.progress.attr_max[i] {
                // recover lost Int; won't increase current max
                let gain = self.rnd(4) as i32;
                let p = &mut self.progress;
                p.attr_base[i] = (p.attr_base[i] + gain).min(p.attr_max[i]);
            }
            self.exercise(Attr::Wis, true, events);
        }
        if let Some(d) = dmg_p {
            *d += xtra_dmg; // a Rider takes extra damage too
        }
        // targeting another mind flayer or your own underlying species is
        // cannibalism
        if let Some(pm) = species.filter(|_| self.ending.game.is_none()) {
            self.maybe_cannibal(pm, true, events);
        }
        (MAttk::HIT, false)
    }

    /// eat.c:695-725: the hero's brain is eaten; with no Intelligence left
    /// she dies of brainlessness.
    fn brain_of_hero_eaten(&mut self, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let min = race_stats(self.hero_race).attr_min[A_INT];
        // no such thing as mindless players
        if self.progress.attr_base[A_INT] <= min {
            if self.lifesaved() {
                events.extend(self.end_game(EndHow::Died, Killer::by("brainlessness")));
                // amulet of life saving has now been used up
                say(events, Messages::brain_aside(2, loc));
                // sanity check against adding other forms of life-saving
                let p = self.hero_props.get_mut(Prop::Lifesaved);
                (p.extrinsic, p.intrinsic) = (0, 0);
            } else {
                say(events, &Messages::brain_line(None, 2, loc));
            }
            events.extend(self.end_game(EndHow::Died, Killer::by("brainlessness")));
            // can only get here when in wizard or explore mode and user has
            // explicitly chosen not to die; arbitrarily boost intelligence
            if self.ending.game.is_none() {
                self.progress.attr_base[A_INT] = min + 2;
                say(events, Messages::brain_aside(3, loc));
            }
        }
        self.exercise(Attr::Wis, false, events);
        // caller handles Int and memory loss
    }

    /// eat.c:727-746: a monster eats another's brain. Returns C's result
    /// and `give_nutrit`.
    fn mon_eats_brain(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        pd: &nethacked_data::MonsterDef,
        (xtra_dmg, visflag): (i32, bool),
        dmg_p: Option<&mut i32>,
        events: &mut Vec<GameEvent>,
    ) -> (MAttk, bool) {
        let loc = self.locale;
        let spotted = visflag && self.canspotmon(&self.arena.actors[mdef]);
        if mondata::mindless(pd) {
            if spotted {
                let who = monnam_cap(&self.monster_view(mdef), loc);
                say(events, &Messages::doesnt_notice(&who, loc));
            }
            return (MAttk::MISS, false);
        }
        let mut none = 0; // C's callers always pass dmg_p here
        let d = dmg_p.unwrap_or(&mut none);
        if mondata::is_rider(pd) {
            self.mondied(magr, events);
            *d += xtra_dmg; // Rider takes extra damage regardless of whether attacker dies
            let died = self.arena.actors[magr].hp == 0;
            return (if died { MAttk::AGR_DIED } else { MAttk::HIT }, false);
        }
        *d += xtra_dmg;
        if *d >= self.arena.actors[mdef].hp as i32 && spotted {
            let whose = self.brain_owner(mdef);
            say(events, &Messages::brain_line(whose.as_deref(), 2, loc));
        }
        (MAttk::HIT, true)
    }
}

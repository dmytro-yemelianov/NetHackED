//! The end of `doseduce` (mhitu.c:2136-2306): a hero still in armor is let
//! go; else the night, good or bad by her charisma and intelligence, the
//! fee, and the seducer leaves.

use nethacked_arena::{ActorId, ActorSex};
use nethacked_core::alignlim;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::monnam::{monnam_cap, noit_mon_nam, noit_monnam_cap, pronoun_gender};
use nethacked_i18n::{Messages, NightLine};
use nethacked_types::Alignment;

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::monmove::RLOC_MSG;
use crate::question::{Seduction, Undress};
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// After the armor: the night, or her regret when the suit or the cloak
    /// is still on; 1.
    // C: mhitu.c doseduce
    pub(super) fn seduce_night(
        &mut self,
        mon: ActorId,
        s: &Seduction,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if self.carry.goto.utotype != 0 || !self.m_next2u(mon) {
            return 1;
        }
        let dressed = [Undress::Suit, Undress::Cloak]
            .iter()
            .any(|u| self.undress_piece(*u).is_some());
        if dressed {
            let female = self.arena.actors[mon].sex == Some(ActorSex::Female);
            if !self.deaf() && self.leap_day() && female {
                // have her call your gloves by their correct name, possibly
                // revealing them to you
                let gloves = self.u_carried_gloves().map(|g| {
                    self.observe_object(g);
                    self.yname_observe(g)
                });
                say(
                    events,
                    &Messages::you_owe_me(gloves.as_deref(), self.locale),
                );
            } else if !self.deaf() {
                say(
                    events,
                    &Messages::such_a_pity(self.hero_female(), self.locale),
                );
            } else if s.seewho {
                let who = monnam_cap(&self.monster_view(mon), self.locale);
                say(events, &Messages::appears_to_sigh(&who, self.locale));
            } // else no regret message if can't see or hear seducer
            self.seducer_rlocs(mon, events);
            return 1;
        }
        if self.hero_alignment() == Alignment::Chaotic {
            let lim = alignlim(self.scheduler.turn);
            self.adjalign_with(1, lim);
        }
        // by this point you have discovered mon's identity, blind or not...
        let who = noit_mon_nam(&self.monster_view(mon), self.locale);
        say(events, &Messages::time_stands_still(&who, self.locale));
        // a total over 32 counts as 32: a bad end at 2/35 at best
        let attr_tot = self.acurr(Attr::Cha) + self.acurr(Attr::Int);
        if self.rn2(35) as i32 > attr_tot.min(32) {
            self.night_bad(mon, events);
        } else {
            self.night_good(mon, events);
        }
        self.seduce_fee(mon, events);
        if self.rn2(25) == 0 {
            self.arena.actors[mon].is_cancelled = true; // monster is worn out
        }
        self.seducer_rlocs(mon, events);
        1
    }

    /// `if (!tele_restrict(mon)) (void) rloc(mon, RLOC_MSG);`
    fn seducer_rlocs(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if !self.tele_restrict(mon, events) {
            self.rloc(mon, RLOC_MSG, events);
        }
    }

    /// She enjoyed it more (`rn2(5)`): energy, Con, Wis, a level or hit
    /// points. She is not tired.
    // C: mhitu.c doseduce
    fn night_bad(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let who = noit_monnam_cap(&self.monster_view(mon), self.locale);
        say(events, &Messages::enjoyed_more(&who, false, self.locale));
        let line = |w: &Self, l| Messages::night_line(l, w.locale);
        match self.rn2(5) {
            0 => {
                say(events, line(self, NightLine::Drained));
                self.player_pw = 0;
                let loss = self.rnd(if self.half_physical_damage() { 5 } else { 10 });
                self.player_max_pw = self.player_max_pw.saturating_sub(loss);
                self.exercise(Attr::Con, false, events);
            }
            1 => {
                say(events, line(self, NightLine::DownInTheDumps));
                self.adjattrib_into(Attr::Con, -1, 1, events);
                self.exercise(Attr::Con, false, events);
            }
            2 => {
                say(events, line(self, NightLine::SensesDulled));
                self.adjattrib_into(Attr::Wis, -1, 1, events);
                self.exercise(Attr::Wis, false, events);
            }
            3 => {
                if !self.resists_drli(self.player_id) {
                    say(events, line(self, NightLine::OutOfShape));
                    self.losexp(Some("overexertion"), events);
                } else {
                    say(events, line(self, NightLine::CuriousFeeling));
                }
                for a in [Attr::Con, Attr::Dex, Attr::Wis] {
                    self.exercise(a, false, events);
                }
            }
            _ => {
                say(events, line(self, NightLine::Exhausted));
                self.exercise(Attr::Str, false, events);
                let tmp = self.rn1(10, 6);
                let dmg = maybe_half_phys(tmp, self.half_physical_damage());
                self.losehp(dmg, Killer::by("exhaustion"), events);
            }
        }
    }

    /// The hero enjoyed it more (`rn2(5)`): energy, Con, Wis, a level or
    /// her health; she is worn out for `rnd(100)` turns.
    // C: mhitu.c doseduce
    fn night_good(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.arena.actors[mon].mspec_used = self.rnd(100).min(255) as u8; // monster is worn out
        let who = noit_mon_nam(&self.monster_view(mon), self.locale);
        say(events, &Messages::enjoyed_more(&who, true, self.locale));
        let line = |w: &Self, l| Messages::night_line(l, w.locale);
        match self.rn2(5) {
            0 => {
                say(events, line(self, NightLine::FullPotential));
                self.exercise(Attr::Con, true, events);
                self.player_max_pw += self.rnd(5);
                self.player_pw = self.player_max_pw;
                self.raise_uenpeak();
            }
            1 => {
                say(events, line(self, NightLine::DoItAgain));
                self.adjattrib_into(Attr::Con, 1, 1, events);
                self.exercise(Attr::Con, true, events);
            }
            2 => {
                say(events, &Messages::always_remember(&who, self.locale));
                self.adjattrib_into(Attr::Wis, 1, 1, events);
                self.exercise(Attr::Wis, true, events);
            }
            3 => {
                say(events, line(self, NightLine::Educational));
                self.pluslvl(false, events);
                self.exercise(Attr::Wis, true, events);
            }
            _ => {
                say(events, line(self, NightLine::RestoredToHealth));
                let (_, max) = self.uhp();
                self.set_uhp(max, max);
                if self.hero.upolyd() {
                    if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                        p.hp = p.max_hp; // u.mh = u.mhmax
                    }
                }
                self.exercise(Attr::Str, true, events);
            }
        }
    }

    /// Her fee: none from a pet, refused by charisma (`rn2(20)`), not from a
    /// leprechaun; else `rnd(umoney + 10) + 500`, a fifth when she is
    /// peaceful, at most the purse.
    // C: mhitu.c doseduce
    fn seduce_fee(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let view = self.monster_view(mon);
        let who = noit_monnam_cap(&view, self.locale);
        if self.arena.actors[mon].is_tame {
            // don't charge
        } else if (self.rn2(20) as i32) < self.acurr(Attr::Cha) {
            let him = pronoun_gender(&view, true).him(self.locale);
            say(events, &Messages::demands_pay(&who, him, self.locale));
        } else if self.hero.upolyd()
            && self
                .youmonst_data()
                .is_some_and(|d| d.id == Some(M::LEPRECHAUN))
        {
            say(events, &Messages::fails_to_take_gold(&who, self.locale));
        } else {
            let umoney = self.money_cnt();
            let largest = i64::from(i32::MAX); // LARGEST_INT
            let mut cost = match umoney > largest - 10 {
                true => i64::from(self.rnd(largest as u32)) + 500,
                false => i64::from(self.rnd((umoney + 10) as u32)) + 500,
            };
            if self.arena.actors[mon].is_peaceful {
                cost = (cost / 5).max(1);
            }
            cost = cost.min(umoney);
            if cost == 0 {
                say(events, Messages::on_the_house(self.deaf(), self.locale));
            } else {
                let cur = self.currency(cost);
                let line = Messages::takes_for_services(&who, cost, &cur, self.locale);
                say(events, &line);
                self.money2mon(mon, cost, events);
            }
        }
    }
}

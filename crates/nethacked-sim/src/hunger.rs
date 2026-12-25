//! The hero's hunger state (C eat.c newuhs, morehungry, init_uhunger),
//! with fainting and Weak's Str loss. The per-turn hunger is `turns.rs`
//! gethungry.

use nethacked_core::nutrition::HungerState;
use nethacked_data::{Prop, RaceId, RoleId};
use nethacked_i18n::{Messages, SelfTouch};

use crate::attributes::Attr;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::helpless::{AfterNmv, MultiReason, NoMoveMsg};
use crate::occupation::Occupation;
use crate::world::{say, SimulationWorld};

/// C `newuhs`'s `newhs`: STARVED is never computed here.
pub(crate) fn newhs(h: i32) -> HungerState {
    match h {
        h if h > 1000 => HungerState::Satiated,
        h if h > 150 => HungerState::Normal,
        h if h > 50 => HungerState::Hungry,
        h if h > 0 => HungerState::Weak,
        _ => HungerState::Fainting,
    }
}

/// The states in the order of C's numbers: SATIATED 0 ... STARVED 6.
// C: hack.h hunger_state_types
pub(crate) const C_UHS: [HungerState; 7] = [
    HungerState::Satiated,
    HungerState::Normal,
    HungerState::Hungry,
    HungerState::Weak,
    HungerState::Fainting,
    HungerState::Fainted,
    HungerState::Starved,
];

impl SimulationWorld {
    /// C `u.uhs`.
    pub fn hunger_state(&self) -> HungerState {
        self.uhs
    }

    /// C `u.uhs` as its number.
    // C: hack.h u.uhs
    pub(crate) fn u_uhs(&self) -> i64 {
        let at = C_UHS.iter().position(|s| *s == self.uhs);
        at.map_or(0, |i| i as i64)
    }

    /// C `morehungry(num)`: nutrition down by `num`, then `newuhs(TRUE)`.
    // C: eat.c morehungry
    pub(crate) fn more_hungry(&mut self, num: i32, events: &mut Vec<GameEvent>) {
        self.player_nutrition = self.player_nutrition.saturating_sub(num);
        self.newuhs(true, events);
    }

    /// Whether she eats: `occupation == eatfood || force_save_hs`.
    // C: part of eat.c newuhs, lesshungry
    pub(crate) fn takes_a_bite(&self) -> bool {
        self.moveloop.force_save_hs
            || matches!(self.moveloop.occupation, Some(Occupation::Eating(_)))
    }

    /// C `newuhs(incr)`: `u.uhs` follows the nutrition: fainting or starving
    /// below 1, Weak's Str loss, the hungry and weak lines, and a hero left
    /// without hit points dies "from hunger and exhaustion". During a meal
    /// the state it began in is kept, and compared at its end.
    // C: eat.c newuhs
    pub(crate) fn newuhs(&mut self, incr: bool, events: &mut Vec<GameEvent>) {
        if self.takes_a_bite() {
            return self.newuhs_of_meal();
        }
        if let Some(began) = self.moveloop.save_hs.take() {
            self.uhs = began;
        }
        let mut now = newhs(self.player_nutrition);
        if now == HungerState::Fainting {
            match self.faint_or_starve(events) {
                Some(state) => now = state,
                None => return,
            }
        }
        if now == self.uhs {
            return;
        }
        self.weak_str_loss(self.uhs, now);
        self.hunger_line(now, incr, events);
        self.uhs = now;
        let hp = self.arena.actors.get(self.player_id).map_or(1, |p| p.hp);
        if hp < 1 && self.ending.game.is_none() {
            say(events, Messages::die_from_exhaustion(self.locale));
            events.extend(self.end_game(EndHow::Starving, Killer::by("exhaustion")));
        }
    }

    /// C `newuhs` at FAINTING: from Weak or better, or by a high
    /// `rn2(20 - h/10)`, a hero who is not helpless faints for `10 - h/10` turns;
    /// otherwise below `-(100 + 10 * Con)` she starves. Returns the new state,
    /// none when she starved.
    // C: eat.c newuhs
    fn faint_or_starve(&mut self, events: &mut Vec<GameEvent>) -> Option<HungerState> {
        let h = self.player_nutrition;
        let div = h.signum() * ((h.abs() + 5) / 10);
        let mut now = match self.fainted() {
            true => HungerState::Fainted,
            false => HungerState::Fainting,
        };
        if self.uhs >= HungerState::Weak || self.rn2((20 - div) as u32) >= 19 {
            if !self.fainted() && !self.hero_helpless() {
                let duration = 10 - div;
                self.stop_occupation(events);
                say(events, Messages::faint_from_hunger(self.locale));
                self.incr_itimeout(Prop::Deaf, duration);
                let why = MultiReason::FaintedFromHunger;
                self.nomul_helpless(duration as u32, NoMoveMsg::RegainConsciousness, why);
                self.moveloop.afternmv = Some(AfterNmv::Unfaint);
                now = HungerState::Fainted;
                if !self.levitation() {
                    self.selftouch(SelfTouch::Falling, events);
                }
            }
        } else if h < -(100 + 10 * self.acurr(Attr::Con)) {
            self.uhs = HungerState::Starved;
            say(events, nethacked_i18n::t("starved", self.locale));
            events.extend(self.end_game(EndHow::Starving, Killer::by("starvation")));
            return None;
        }
        Some(now)
    }

    /// C `newuhs` during a meal (`occupation == eatfood`, or the first
    /// bite's `force_save_hs`): the state the meal began in is kept, once,
    /// for its end.
    // C: eat.c newuhs
    fn newuhs_of_meal(&mut self) {
        self.moveloop.save_hs.get_or_insert(self.uhs);
        self.uhs = newhs(self.player_nutrition);
    }

    /// C `newuhs`: becoming Weak or worse from better takes a point of Str
    /// (`ATEMP(A_STR) = -1`), getting better than Weak gives it back (`=
    /// 0`); both override Fixed_abil.
    // C: eat.c newuhs
    fn weak_str_loss(&mut self, was: HungerState, now: HungerState) {
        let weak = |s: HungerState| s <= HungerState::Weak; // C `>= WEAK`
        if weak(now) != weak(was) {
            self.progress.atemp[Attr::Str.index()] = if weak(now) { -1 } else { 0 };
        }
    }

    /// C `init_uhunger` (life saving): 900 nutrition, NOT_HUNGRY, and
    /// Weak's Str loss given back with `encumber_msg`.
    // C: eat.c init_uhunger
    pub(crate) fn init_uhunger(&mut self, events: &mut Vec<GameEvent>) {
        self.player_nutrition = 900;
        self.uhs = HungerState::Normal;
        let str_loss = &mut self.progress.atemp[Attr::Str.index()];
        if *str_loss < 0 {
            *str_loss = 0;
            self.encumber_msg(events);
        }
    }

    /// C `newuhs`'s HUNGRY and WEAK lines; growing hungrier stops an
    /// occupation and a count (`end_running`).
    // C: eat.c newuhs
    fn hunger_line(&mut self, now: HungerState, incr: bool, events: &mut Vec<GameEvent>) {
        let hallu = self.hallucination();
        let (h, locale) = (self.player_nutrition, self.locale);
        let line = match now {
            HungerState::Hungry => Messages::feel_hungry(hallu, incr, h < 145, locale),
            HungerState::Weak => {
                let who = self.needs_food_badly().filter(|_| incr);
                Messages::feel_weak(hallu, incr, h < 45, who, locale)
            }
            _ => return,
        };
        say(events, line);
        // a meal and the opening of a tin go on
        let eats = Occupation::is_meal;
        let busy = self.moveloop.occupation.as_ref().is_some_and(|o| !eats(o));
        if incr && busy {
            self.stop_occupation(events);
        }
        self.end_running(true);
    }

    /// C `newuhs`: Wizards, Valkyries (`urole.name.m`) and Elves "need
    /// food, badly".
    fn needs_food_badly(&self) -> Option<&'static str> {
        match self.role_id {
            Some(RoleId::Wizard) => Some("Wizard"),
            Some(RoleId::Valkyrie) => Some("Valkyrie"),
            _ if self.hero_race == RaceId::Elf => Some("Elf"),
            _ => None,
        }
    }
}

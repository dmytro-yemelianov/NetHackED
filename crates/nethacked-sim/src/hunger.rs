//! The hero's hunger state (C eat.c newuhs, morehungry, init_uhunger),
//! with fainting and Weak's Str loss. The per-turn hunger is `turns.rs`
//! gethungry. C keeps `u.uhs`; here it is the state of the nutrition
//! (before a meal, `save_hs`), FAINTED is [`SimulationWorld::fainted`] and
//! STARVED `moveloop.starved`.

use nethacked_core::nutrition::HungerState;
use nethacked_data::{RaceId, RoleId};
use nethacked_i18n::{Messages, SelfTouch};

use crate::attributes::Attr;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::helpless::{MultiReason, NoMoveMsg};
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

impl SimulationWorld {
    /// C `u.uhs`: Starved only once she starved to death, otherwise the
    /// state of her nutrition; while she lies fainted (C FAINTED, see
    /// [`Self::fainted`]) it is Fainting.
    pub fn hunger_state(&self) -> HungerState {
        if self.moveloop.starved {
            return HungerState::Starved;
        }
        newhs(self.player_nutrition)
    }

    /// C `u.uhs` as its number: SATIATED 0, NOT_HUNGRY 1, HUNGRY 2, WEAK 3,
    /// FAINTING 4, FAINTED 5, STARVED 6 (hack.h).
    // C: hack.h u.uhs
    pub(crate) fn u_uhs(&self) -> i64 {
        if self.moveloop.fainted {
            return 5;
        }
        match self.hunger_state() {
            HungerState::Satiated => 0,
            HungerState::Normal => 1,
            HungerState::Hungry => 2,
            HungerState::Weak => 3,
            HungerState::Fainting => 4,
            HungerState::Starved => 6,
        }
    }

    /// C `morehungry(num)`: nutrition down by `num`, then `newuhs(TRUE)`.
    // C: eat.c morehungry
    pub(crate) fn more_hungry(&mut self, num: i32, events: &mut Vec<GameEvent>) {
        let old = self.player_nutrition;
        self.player_nutrition = old.saturating_sub(num);
        self.newuhs(old, true, events);
    }

    /// C `newuhs(incr)` after nutrition changed from `old` (after a meal,
    /// from the state it began in): fainting or starving below 1, Weak's
    /// Str loss, the hungry and weak lines, and a hero left without hit
    /// points dies "from hunger and exhaustion". During a meal only the
    /// state it began in is kept.
    // C: eat.c newuhs
    pub(crate) fn newuhs(&mut self, old: i32, incr: bool, events: &mut Vec<GameEvent>) {
        if matches!(self.moveloop.occupation, Some(Occupation::Eating(_))) {
            self.save_hs(old);
            return;
        }
        let was = self.moveloop.save_hs.take().unwrap_or(newhs(old));
        let was_fainted = self.moveloop.fainted;
        let now = newhs(self.player_nutrition);
        if now == HungerState::Fainting && self.faint_or_starve(was, events) {
            return;
        }
        if now == was && self.moveloop.fainted == was_fainted {
            return;
        }
        self.weak_str_loss(was, now);
        self.hunger_line(now, incr, events);
        let hp = self.arena.actors.get(self.player_id).map_or(1, |p| p.hp);
        if hp < 1 && self.ending.game.is_none() {
            say(events, Messages::die_from_exhaustion(self.locale));
            events.extend(self.end_game(EndHow::Starving, Killer::by("exhaustion")));
        }
    }

    /// C `newuhs` at FAINTING: from Weak or better, or by a high
    /// `rn2(20 - h/10)`, a hero who is not helpless faints for `10 - h/10` turns;
    /// otherwise below `-(100 + 10 * Con)` she starves. Returns whether she
    /// starved.
    // not modelled: the deafness of the faint (M7)
    // C: eat.c newuhs
    fn faint_or_starve(&mut self, was: HungerState, events: &mut Vec<GameEvent>) -> bool {
        let h = self.player_nutrition;
        let div = h.signum() * ((h.abs() + 5) / 10);
        if was >= HungerState::Weak || self.rn2((20 - div) as u32) >= 19 {
            if !self.moveloop.fainted && !self.hero_helpless() {
                self.stop_occupation(events);
                say(events, Messages::faint_from_hunger(self.locale));
                let why = MultiReason::FaintedFromHunger;
                self.nomul_helpless((10 - div) as u32, NoMoveMsg::RegainConsciousness, why);
                self.moveloop.fainted = true;
                if !self.levitation() {
                    self.selftouch(SelfTouch::Falling, events);
                }
            }
            return false;
        }
        if h >= -(100 + 10 * self.acurr(Attr::Con)) {
            return false;
        }
        (self.moveloop.fainted, self.moveloop.starved) = (false, true);
        say(events, nethacked_i18n::t("starved", self.locale));
        events.extend(self.end_game(EndHow::Starving, Killer::by("starvation")));
        true
    }

    /// C `newuhs` during a meal (`occupation == eatfood`, or the first
    /// bite's `force_save_hs`): the state before nutrition left `old` is
    /// kept, once, for the meal's end.
    // C: eat.c newuhs
    pub(crate) fn save_hs(&mut self, old: i32) {
        self.moveloop.save_hs.get_or_insert(newhs(old));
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
        (self.moveloop.fainted, self.moveloop.starved) = (false, false);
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
        if incr && self.moveloop.occupation.is_some() {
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

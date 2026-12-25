//! Eating too much (C eat.c `lesshungry`, `choke`).

use nethacked_arena::ItemId;
use nethacked_core::HungerState;
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_i18n::{MealLine, Messages};
use nethacked_types::{Alignment, ItemClass};

use crate::attributes::Attr;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::helpless::NoMoveMsg;
use crate::occupation::Occupation;
use crate::question::ItemsAsk;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `choke(food)`: to a full belly all food is bad.
    // C: eat.c choke
    pub(super) fn choke(&mut self, food: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let strangler = food.is_some_and(|f| self.otyp(f) == Some(K::AMULET_OF_STRANGULATION));
        // only happens if you were satiated
        if self.uhs != HungerState::Satiated {
            if !strangler {
                return;
            }
        } else if self.role_id == Some(RoleId::Knight) && self.hero_alignment() == Alignment::Lawful
        {
            self.adjalign_now(-1); // gluttony is unchivalrous
            say(events, MealLine::Glutton.text(self.locale));
        }
        self.exercise(Attr::Con, false, events);
        let hunger = self.hunger();
        if self.breathless() || hunger || (!self.strangled() && self.rn2(20) == 0) {
            // choking by eating AoS doesn't involve stuffing yourself
            if strangler {
                return say(events, MealLine::ChokeButRecover.text(self.locale));
            }
            say(events, MealLine::StuffAndVomit.text(self.locale));
            // just got very sick!
            let lost = if hunger {
                self.player_nutrition - 60
            } else {
                1000
            };
            self.more_hungry(lost, events);
            if self.ending.game.is_none() {
                self.vomit(events);
            }
            return;
        }
        let killer = match food {
            Some(food) => {
                let word = self.foodword(food);
                say(events, &Messages::choke_over(word, self.locale));
                match self.arena.items[food].class {
                    ItemClass::Coin => Killer::an("very rich meal"),
                    _ => Killer::by(self.killer_xname_observe(food)),
                }
            }
            None => {
                say(events, MealLine::ChokeOverIt.text(self.locale));
                Killer::an("quick snack")
            }
        };
        say(events, Messages::you_die(self.locale));
        events.extend(self.end_game(EndHow::Choking, killer));
    }

    /// C `lesshungry(num)`, after eating and after drinking fruit juice.
    // C: eat.c lesshungry
    pub(crate) fn lesshungry(&mut self, num: i32, events: &mut Vec<GameEvent>) {
        let iseating = matches!(self.moveloop.occupation, Some(Occupation::Eating(_)));
        self.lesshungry_at(num, iseating, events);
    }

    /// `lesshungry`; `iseating` also during the first bite, `force_save_hs`.
    // C: part of eat.c lesshungry
    pub(super) fn lesshungry_at(&mut self, num: i32, iseating: bool, events: &mut Vec<GameEvent>) {
        self.player_nutrition += num;
        if self.player_nutrition >= 2000 {
            if !iseating {
                let opening = self.moveloop.occupation == Some(Occupation::OpeningTin);
                let tin = self.moveloop.tin.tin.filter(|_| opening);
                self.choke(tin, events); // no reset_eat()
            } else if self.moveloop.victual.canchoke {
                self.choke(self.moveloop.victual.piece, events);
                self.reset_eat();
            }
            if self.ending.game.is_some() {
                return;
            }
        } else if self.player_nutrition >= 1500 && !self.hunger() {
            self.nearly_full(events);
        }
        match iseating {
            true => self.newuhs_of_meal(),
            false => self.newuhs(false, events),
        }
    }

    /// Reports when you're nearly full so all eating warns when you're about
    /// to choke.
    // C: part of eat.c lesshungry
    fn nearly_full(&mut self, events: &mut Vec<GameEvent>) {
        let v = &mut self.moveloop.victual;
        if v.eating && v.fullwarn {
            return;
        }
        v.fullwarn |= v.eating;
        // food with one bite left will not survive a stop
        let asks = v.eating && v.canchoke && v.reqtime > v.usedtime + 1;
        let eating = v.eating;
        say(events, Messages::hard_time_getting_it_down(self.locale));
        self.moveloop.nomovemsg = Some(NoMoveMsg::FinallyFinished);
        self.moveloop.can_move_again = false;
        if !eating {
            self.hero.afflictions.transient.helpless = 2;
        }
        if asks {
            let prompt = Messages::continue_eating(self.locale).to_string();
            self.ask_items(ItemsAsk::ContinueEating, prompt, Vec::new());
        }
    }

    /// The answer to "Continue eating?"; the bite it was asked over is taken.
    // C: part of eat.c lesshungry
    pub(crate) fn continue_eating(&mut self, go_on: bool) {
        if !go_on {
            self.reset_eat();
            self.moveloop.nomovemsg = None;
        }
    }
}

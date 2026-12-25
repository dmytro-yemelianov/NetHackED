//! The ball falls on a punished hero, and drags her down the stairs (C
//! ball.c `ballrelease`, `ballfall`, `drag_down`, `litter`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_i18n::grammar::otense;
use nethacked_i18n::{BallLine, Messages};

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::exercise::gold_weight;
use crate::trap::parts::Part;
use crate::world::{maybe_half_phys, say, SimulationWorld};

const DRAGGED_DOWN: &str = "dragged downstairs by an iron ball";

impl SimulationWorld {
    /// C `ballrelease(showmsg)`: she lets go of the ball she carries.
    // C: ball.c ballrelease
    pub(crate) fn ballrelease(&mut self, showmsg: bool, events: &mut Vec<GameEvent>) {
        let Some((ball, _, true)) = self.ball_and_chain() else {
            return;
        };
        if self.welded_learn(Some(ball)) {
            return;
        }
        if showmsg {
            self.say_ball(BallLine::Startled, events);
        }
        self.leave_slots(ball, events);
        // freeinv will also run setnotworn
        self.freeinv(ball, events);
        self.encumber_msg(events);
    }

    /// C `ballfall()`: the ball comes down with her, maybe on her head.
    // C: ball.c ballfall
    pub(crate) fn ballfall(&mut self, events: &mut Vec<GameEvent>) {
        let Some((ball, _, carried)) = self.ball_and_chain() else {
            return;
        };
        if carried && self.welded_learn(Some(ball)) {
            return;
        }
        let beside = self.ball_xy() != self.hero_coord();
        let gets_hit = beside && self.uwep() != Some(ball) && self.rn2(5) != 0;
        self.ballrelease(true, events);
        if !gets_hit {
            return;
        }
        let mut dmg = self.rn1(7, 25);
        let head = self.body_part(self.player_id, Part::Head);
        say(events, &Messages::ball_falls_on(head, self.locale));
        if let Some(uarmh) = self.worn.uarmh {
            if self.hard_helmet(uarmh) {
                say(events, Messages::fortunately_hard_helmet(self.locale));
                dmg = 3;
            } else {
                let hat = self.yname2_observe(uarmh);
                say(events, &Messages::does_not_protect_you(&hat, self.locale));
            }
        }
        let dmg = maybe_half_phys(dmg, self.half_physical_damage());
        let killer = Killer::bare("crunched in the head by an iron ball");
        self.losehp(dmg, killer, events);
    }

    /// C `drag_down()`: a punished hero falls down the stairs with her ball.
    /// It falls forward out of her hands, or strikes her from behind.
    // not modelled: `cls`, the display's (M8)
    // C: ball.c drag_down
    pub(crate) fn drag_down(&mut self, events: &mut Vec<GameEvent>) {
        let Some((ball, _, carried)) = self.ball_and_chain() else {
            return;
        };
        let uwep = self.uwep();
        let forward = carried && (uwep.is_none_or(|w| w == ball) || self.rn2(3) == 0);
        if carried && !self.welded_learn(Some(ball)) {
            self.say_ball(BallLine::LoseGrip, events);
        }
        if forward {
            if self.rn2(6) != 0 {
                self.dragged_downstairs(6, events);
            }
            return;
        }
        let mut dragchance = 3;
        if self.rn2(2) != 0 {
            self.say_ball(BallLine::SmacksIntoYou, events);
            let dmg = self.rnd(20) as i32;
            let dmg = maybe_half_phys(dmg, self.half_physical_damage());
            if self.losehp(dmg, Killer::an("iron ball collision"), events) {
                return;
            }
            self.exercise(Attr::Str, false, events);
            dragchance -= 2;
        }
        if dragchance >= self.rnd(6) {
            self.dragged_downstairs(3, events);
        }
    }

    /// `drag_down`'s fall: `rnd(sides)` hit points and what she litters. The
    /// ball that struck from behind (3 sides) also abuses her Strength.
    // C: ball.c drag_down
    fn dragged_downstairs(&mut self, sides: u32, events: &mut Vec<GameEvent>) {
        self.say_ball(BallLine::DragsDownstairs, events);
        let dmg = maybe_half_phys(self.rnd(sides) as i32, self.half_physical_damage());
        if self.losehp(dmg, Killer::bare(DRAGGED_DOWN), events) {
            return;
        }
        if sides == 3 {
            self.exercise(Attr::Str, false, events);
        }
        self.litter(events);
    }

    /// C `litter()`: she loses things on the way down, the heavier the
    /// likelier. The gold is the first object of C's inventory.
    // C: ball.c litter
    fn litter(&mut self, events: &mut Vec<GameEvent>) {
        let capacity = self.hero_weight_capacity();
        if self.player_gold > 0 && self.rnd(capacity) <= gold_weight(self.player_gold) {
            let coins = self.purse_coins(self.player_gold);
            // named while it is still hers
            let hers = ItemLocation::CarriedBy(self.player_id);
            self.arena.set_location(coins, hers);
            self.say_littered(coins, events);
            self.arena.set_location(coins, ItemLocation::Limbo);
            self.hitfloor(coins, false, events);
        }
        for otmp in self.invent() {
            if Some(otmp) == self.worn.uball || self.rnd(capacity) > self.weight(otmp) {
                continue;
            }
            if self.canletgo(otmp, "", events) {
                self.say_littered(otmp, events);
                self.setnotworn_said(otmp, events);
                self.freeinv(otmp, events);
                self.hitfloor(otmp, false, events);
            }
        }
    }

    // C: part of ball.c litter
    fn say_littered(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let what = self.yname_observe(otmp);
        let one = self.arena.items[otmp].quantity == 1;
        let fall = otense(self.is_plural(otmp), "fall");
        let line = Messages::litter_falls(&what, one, &fall, self.locale);
        say(events, &line);
    }

    pub(super) fn say_ball(&self, line: BallLine, events: &mut Vec<GameEvent>) {
        say(events, Messages::ball_line(line, self.locale));
    }
}

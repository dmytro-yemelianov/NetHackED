//! A monster helped out of a pit (trap.c), card T4.

use nethacked_arena::ActorId;
use nethacked_core::ac::ArmorSlot;
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::mondata::{mindless, touch_petrifies};
use nethacked_i18n::grammar::{an, makeplural};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::Messages;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::monnam::mon_pmname;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `Monnam(mtmp)`.
    pub(super) fn monnam_up(&mut self, mtmp: ActorId) -> String {
        monnam_cap(&self.augmented_view(mtmp), self.locale)
    }

    /// C `makeplural(body_part(part))` of the hero.
    pub(super) fn her_parts(&self, part: Part) -> String {
        makeplural(self.body_part(self.player_id, part))
    }

    /// C `try_lift(mtmp, ttmp, xtra_wt, stuff)`: whether she can lift
    /// `mtmp` out of the pit at `at`; `stuff` counts what it carries.
    // C: trap.c try_lift
    fn try_lift(
        &mut self,
        mtmp: ActorId,
        at: Coord,
        (xtra_wt, stuff): (i64, bool),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.calc_capacity(xtra_wt) < EncumbranceTier::Strained {
            return true;
        }
        let who = self.monnam_up(mtmp);
        say(
            events,
            &Messages::too_heavy_to_lift(&who, stuff, self.locale),
        );
        let m = &self.arena.actors[mtmp];
        let thankful = !m.is_peaceful && m.mon.mcanmove && !self.trap_madeby_u(at);
        let thinks = |d: &nethacked_data::MonsterDef| !mindless(d) && d.glyph != '@';
        if thankful && self.mdat(mtmp).is_some_and(thinks) && self.rnl(10) < 3 {
            self.arena.actors[mtmp].is_peaceful = true;
            self.set_malign(mtmp); // reset alignment
            let who = self.monnam_up(mtmp);
            say(events, &Messages::nice_of_you_to_try(&who, self.locale));
        }
        false
    }

    /// C `help_monster_out(mtmp, ttmp)`: the trapped `mtmp` out of the pit
    /// at `at`. Levitation does not matter, as when she hits monsters.
    // C: trap.c help_monster_out
    pub(super) fn help_monster_out(
        &mut self,
        mtmp: ActorId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let loc = self.locale;
        if !self.arena.actors[mtmp].mon.mtrapped {
            let who = self.monnam_up(mtmp);
            say(events, &Messages::isnt_trapped(&who, loc));
            return 0;
        }
        // Do you have the necessary capacity to lift anything?
        if self.check_capacity(events) {
            return 1;
        }
        // Will our hero succeed?
        let uprob = self.untrap_prob(at);
        let arms = self.her_parts(Part::Arm);
        let who = self.mon_nam(&self.arena.actors[mtmp]);
        if uprob && !self.mon_helpless(mtmp) {
            say(events, &Messages::backs_away(&arms, &who, loc));
            return 1;
        }
        // need to do cockatrice check first if sleeping or paralyzed
        if self.stoned_by_helping(mtmp, events) {
            return 1;
        }
        if uprob {
            say(events, &Messages::no_firm_grasp(&who, loc));
            self.awakens(mtmp, events);
            return 1;
        }
        say(events, &Messages::reach_out_and_grab(&arms, &who, loc));
        let mfrozen = u32::from(self.arena.actors[mtmp].mon.mfrozen);
        if !self.awakens(mtmp, events) && mfrozen != 0 && self.rn2(mfrozen) == 0 {
            // After such manhandling, perhaps the effect wears off
            let m = &mut self.arena.actors[mtmp].mon;
            (m.mcanmove, m.mfrozen) = (true, 0);
            let who = self.monnam_up(mtmp);
            say(events, &Messages::awakens_or_stirs(&who, true, loc));
        }
        if self.lifts_it(mtmp, at, events) {
            let who = self.mon_nam(&self.arena.actors[mtmp]);
            say(events, &Messages::pull_out_of_the_pit(&who, loc));
            self.arena.actors[mtmp].mon.mtrapped = false;
            self.reward_untrap(at, mtmp, events);
            self.fill_pit(self.arena.actors[mtmp].coord, events);
        }
        1
    }

    /// `help_monster_out`: is the monster too heavy, alone and then with
    /// what it carries?
    // C: trap.c help_monster_out
    fn lifts_it(&mut self, mtmp: ActorId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let cwt = (self.mdat(mtmp)).map_or(0, |d| i64::from(d.body_weight));
        if !self.try_lift(mtmp, at, (cwt, false), events) {
            return false;
        }
        let minvent = self.minvent(mtmp);
        let load: i64 = minvent.iter().map(|o| i64::from(self.weight(*o))).sum();
        minvent.is_empty() || self.try_lift(mtmp, at, (cwt + load, true), events)
    }

    /// `help_monster_out`: a sleeper wakes; whether it slept.
    // C: trap.c help_monster_out
    fn awakens(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let slept = std::mem::take(&mut self.arena.actors[mtmp].mon.msleeping);
        if slept {
            let who = self.monnam_up(mtmp);
            say(
                events,
                &Messages::awakens_or_stirs(&who, false, self.locale),
            );
        }
        slept
    }

    /// `help_monster_out`: is it a cockatrice?.. She grabs it, and that ends
    /// it, whether she lives on or not.
    // not modelled: poly_when_stoned and polymon(PM_STONE_GOLEM): she goes on (M7)
    // C: trap.c help_monster_out
    fn stoned_by_helping(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let petrifies = self.mdat(mtmp).is_some_and(touch_petrifies);
        if !petrifies || self.worn_in(ArmorSlot::Gloves).is_some() || self.stone_resistance() {
            return false;
        }
        let pmname = mon_pmname(self.mdat(mtmp), &self.arena.actors[mtmp]);
        let hands = self.her_parts(Part::Hand);
        let line = Messages::grab_trapped_bare(&pmname, &hands, self.locale);
        say(events, &line);
        let killer = format!("trying to help {} out of a pit", an(&pmname));
        self.instapetrify(&killer, events);
        true
    }
}

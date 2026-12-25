//! What a hero should not eat: the conducts food breaks, her own kind, pets,
//! and the flesh that kills at the first bite.

use nethacked_data::mondata::{acidic, flesh_petrifies, slimeproof, vegan, vegetarian};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, RaceId, RoleId};
use nethacked_i18n::{MealLine, Messages};

use crate::afflict::KILLED_BY_AN;
use crate::attributes::Attr;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::pets::same_race;
use crate::were::were_beastie;
use crate::world::{say, SimulationWorld};

use super::Victual;

impl SimulationWorld {
    /// C `violated_vegetarian`: a monk feels guilty.
    // C: eat.c violated_vegetarian
    pub(crate) fn violated_vegetarian(&mut self, events: &mut Vec<GameEvent>) {
        self.conducts.unvegetarian += 1;
        if self.role_id == Some(RoleId::Monk) {
            say(events, MealLine::Guilty.text(self.locale));
            self.adjalign_now(-1);
        }
    }

    /// C `eating_conducts(pd)`: a meal of `pd` that is no food object.
    // C: eat.c eating_conducts
    pub(crate) fn eating_conducts(&mut self, pd: Mndx, events: &mut Vec<GameEvent>) {
        // not modelled: livelog_printf of the first of each (M8)
        self.conducts.food += 1;
        self.flesh_conducts(pd, events);
    }

    /// The conducts the flesh of `pd` breaks.
    pub(super) fn flesh_conducts(&mut self, pd: Mndx, events: &mut Vec<GameEvent>) {
        let def = &self.ruleset.monsters[pd];
        let (no_vegan, no_vegetarian) = (!vegan(def), !vegetarian(def));
        self.conducts.unvegan += u32::from(no_vegan);
        if no_vegetarian {
            self.violated_vegetarian(events);
        }
    }

    /// C `CANNIBAL_ALLOWED()`.
    // C: eat.c CANNIBAL_ALLOWED
    pub(super) fn cannibal_allowed(&self) -> bool {
        self.role_id == Some(RoleId::Caveman) || self.hero_race == RaceId::Orc
    }

    /// C `maybe_cannibal(pm, allowmsg)`: eating a corpse or egg of one's own
    /// species is usually naughty.
    // C: eat.c maybe_cannibal
    pub(crate) fn maybe_cannibal(
        &mut self,
        pm: Mndx,
        allowmsg: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // one check a move, for the tentacles of a mind flayer
        let moves = self.scheduler.turn as i64;
        if moves == self.marks.ate_brains {
            return false;
        }
        self.marks.ate_brains = moves;
        let fptr = &self.ruleset.monsters[pm]; // food type
        let own = self.your_race(fptr);
        let polyd = self.hero.upolyd();
        let same_form = polyd && self.youmonst_data().is_some_and(|d| same_race(d, fptr));
        let lycan = self.plight.ulycn.and_then(|m| self.ruleset.monsters[m].id);
        let same_beast = lycan.is_some() && fptr.id.and_then(were_beastie) == lycan;
        if self.cannibal_allowed() || !(own || same_form || same_beast) {
            return false;
        }
        if allowmsg {
            if polyd && own {
                say(events, MealLine::BadFeelingInside.text(self.locale));
            }
            say(events, MealLine::Cannibal.text(self.locale));
        }
        self.set_intrinsic(Prop::AggravateMonster, FROMOUTSIDE);
        let luck = self.rn1(4, 2);
        self.change_luck(-luck); // -5..-2
        true
    }

    /// C `cprefx(pm)`: what a corpse, a glob or a tin of `pm` does at the
    /// first taste.
    // C: eat.c cprefx
    pub(crate) fn cprefx(&mut self, pm: Mndx, events: &mut Vec<GameEvent>) {
        self.maybe_cannibal(pm, true, events);
        let id = self.ruleset.monsters[pm].id;
        if flesh_petrifies(&self.ruleset.monsters[pm])
            && !self.stone_resistance()
            && !self.stone_golem_instead(events)
        {
            return self.stoned_by_meal(pm, events);
        }
        match id {
            Some(
                M::LITTLE_DOG | M::DOG | M::LARGE_DOG | M::KITTEN | M::HOUSECAT | M::LARGE_CAT,
            ) => {
                // cannibals are allowed to eat domestic animals without penalty
                if !self.cannibal_allowed() {
                    let pet = self.ruleset.monsters[pm].name.clone();
                    say(events, &Messages::eating_was_bad_idea(&pet, self.locale));
                    self.set_intrinsic(Prop::AggravateMonster, FROMOUTSIDE);
                }
            }
            Some(M::LIZARD) => {
                if self.stoned_left() != 0 {
                    self.fix_petrification(events);
                }
            }
            Some(M::DEATH | M::PESTILENCE | M::FAMINE) => self.fatal_meal(pm, events),
            _ => {
                if id == Some(M::GREEN_SLIME) && self.meal_slimes() {
                    say(events, Messages::slime_touch(3, self.locale));
                    self.make_slimed(10, None, events);
                    self.delayed_killer(Prop::Slimed, KILLED_BY_AN, Some(""));
                }
                if acidic(&self.ruleset.monsters[pm]) && self.stoned_left() != 0 {
                    self.fix_petrification(events);
                }
            }
        }
    }

    /// Whether the slime of a green slime can take hold of her.
    // C: part of eat.c cprefx
    pub(super) fn meal_slimes(&self) -> bool {
        self.slimed_left() == 0
            && !self.unchanging()
            && !self.youmonst_data().is_some_and(slimeproof)
    }

    // C: part of eat.c cprefx
    fn stoned_by_meal(&mut self, pm: Mndx, events: &mut Vec<GameEvent>) {
        // if food was a tin, use it up early to keep it out of bones
        if let Some(tin) = self.opened_tin() {
            self.use_up_tin(tin, events);
        }
        let killer = Killer::by(format!("tasting {} meat", self.ruleset.monsters[pm].name));
        say(events, Messages::toss_up_stoned(self.locale));
        events.extend(self.end_game(EndHow::Stoning, killer));
        if self.meal_piece().is_some() {
            self.moveloop.victual.eating = false;
        }
    }

    /// The flesh of a Rider: a corpse of one revives.
    // C: part of eat.c cprefx
    fn fatal_meal(&mut self, pm: Mndx, events: &mut Vec<GameEvent>) {
        say(events, MealLine::InstantlyFatal.text(self.locale));
        let name = &self.ruleset.monsters[pm].name;
        let killer = Killer::bare(format!("unwisely ate the body of {name}"));
        events.extend(self.end_game(EndHow::Died, killer));
        if self.ending.game.is_some() {
            return;
        }
        // life-saving needed to reach here
        self.exercise(Attr::Wis, false, events);
        let corpse = self
            .meal_piece()
            .filter(|p| self.otyp(*p) == Some(K::CORPSE));
        if corpse.is_some_and(|c| self.revive_corpse(c, events)) {
            self.moveloop.victual = Victual::default();
        }
    }
}

//! A corpse offered on an altar (pray.c `offer_corpse`): its worth, her own race, and what the
//! gods answer.

use nethacked_arena::ItemId;
use nethacked_core::alignlim;
use nethacked_data::mondata::{is_undead, is_unicorn};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_i18n::{makeplural, Messages, OfferLine};
use nethacked_types::Alignment;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::minion::{god_of, sgn};
use crate::priest::amask2align;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// C `MAXVALUE`: the highest corpse value (besides the Wizard's).
// C: pray.c offer_corpse
const MAXVALUE: i32 = 24;
/// C `LUCKMAX`.
// C: you.h
const LUCKMAX: i32 = 10;

impl SimulationWorld {
    pub(super) fn offer_line(&self, line: OfferLine, events: &mut Vec<GameEvent>) {
        say(events, line.text(self.locale));
    }

    /// C's `if (carried(otmp)) useup(otmp); else useupf(otmp, 1L);`.
    // C: part of `consume_offering` (pray.c)
    pub(super) fn use_offering(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        match self.obj_carried(otmp) {
            true => self.useup(otmp),
            false => self.useupf(otmp, 1, events),
        }
    }

    // C: pray.c consume_offering
    pub(super) fn consume_offering(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let ours = self.hero_alignment();
        let line = if self.hallucination() {
            match self.rn2(3) {
                0 => OfferLine::SproutsWings,
                1 => OfferLine::PuffsUp,
                _ => OfferLine::DancingParticles,
            }
        } else {
            match ours {
                Alignment::Lawful if self.blind() => OfferLine::Disappears,
                Alignment::Lawful => OfferLine::FlashOfLight,
                Alignment::Neutral => OfferLine::PlumeOfSmoke,
                _ => OfferLine::BurstOfFlame,
            }
        };
        self.offer_line(line, events);
        self.use_offering(otmp, events);
        self.exercise(Attr::Wis, true, events);
    }

    /// C `sacrifice_value(otmp)`: how tough it was, 0 if it is too old.
    // C: pray.c sacrifice_value
    fn sacrifice_value(&self, otmp: ItemId) -> i32 {
        let Some(m) = self.corpsenm(otmp) else {
            return 0;
        };
        let data = &self.ruleset.monsters[m];
        // C: moves <= peek_at_iced_corpse_age(otmp) + 50
        if data.id != Some(M::ACID_BLOB) && self.iced_corpse_turns(otmp) > 50 {
            return 0;
        }
        let value = data.difficulty + 1;
        match self.arena.items[otmp].obj.oeaten {
            0 => value as i32,
            _ => self.eaten_stat(value, otmp) as i32,
        }
    }

    /// C `eval_offering(otmp, altaralign)`: its value; 0 for nothing, below 0 for an insult.
    // C: pray.c eval_offering
    fn eval_offering(
        &mut self,
        otmp: ItemId,
        altaralign: Alignment,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let value = self.sacrifice_value(otmp);
        let Some(m) = self.corpsenm(otmp).filter(|_| value != 0) else {
            return 0;
        };
        let data = &self.ruleset.monsters[m];
        if is_undead(data) {
            // most undead leave a human corpse; the exception is the wraith,
            // a bonus for chaotics too, unless she refuses to eat such things
            let wraith = data.id == Some(M::WRAITH) && self.conducts.unvegetarian > 0;
            let bonus = self.hero_alignment() != Alignment::Chaotic || wraith;
            return value + i32::from(bonus);
        }
        if !is_unicorn(data) {
            return value;
        }
        let unicalign = god_of(sgn(data.maligntyp));
        self.eval_unicorn(value, unicalign, altaralign, events)
    }

    // C: part of `eval_offering` (pray.c)
    fn eval_unicorn(
        &mut self,
        value: i32,
        unicalign: Alignment,
        altaralign: Alignment,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let ours = self.hero_alignment();
        if unicalign == altaralign {
            // when same as altar, always a very bad action
            say(events, Messages::insult_to(unicalign, self.locale));
            self.adjattrib_into(Attr::Wis, -1, 1, events);
            -1
        } else if ours == altaralign {
            // different from the altar, and the altar is hers: very good
            match self.alignment_record < alignlim(self.scheduler.turn) {
                true => say(events, Messages::appropriately(ours, self.locale)),
                false => self.offer_line(OfferLine::OnTheRightPath, events),
            }
            self.adjalign_now(5);
            value + 3
        } else if unicalign == ours {
            // her own alignment's to another's altar: her god gets angry and
            // it's a conversion
            self.alignment_record = -1;
            1
        } else {
            // an ordinary (well, with a bonus) sacrifice on a cross-aligned altar
            value + 3
        }
    }

    /// C `your_race(ptr)` of the corpse.
    // C: mondata.h your_race
    fn corpse_of_her_race(&self, otmp: ItemId) -> bool {
        let race = self.corpsenm(otmp).map(|m| &self.ruleset.monsters[m]);
        race.is_some_and(|d| d.m2_race == Some(self.hero_race))
    }

    /// C `offer_corpse(otmp, highaltar, altaralign)`.
    // not modelled: the livelog (M8)
    // C: pray.c offer_corpse
    pub(super) fn offer_corpse(
        &mut self,
        otmp: ItemId,
        highaltar: bool,
        altaralign: Alignment,
        events: &mut Vec<GameEvent>,
    ) {
        nethacked_core::conducts::record_altar_action(&mut self.conducts);
        // you're handling this corpse, even if it was killed upon the altar
        self.feel_cockatrice(otmp, true, events);
        if self.ending.game.is_some() || self.rider_corpse_revival(otmp, false, events) {
            return;
        }
        // same race or former pet results apply even if the corpse is too old
        if self.corpse_of_her_race(otmp) {
            self.sacrifice_your_race(otmp, highaltar, altaralign, events);
            return;
        }
        let traits = self.arena.items[otmp].saved_monster_traits.as_ref();
        if traits.is_some_and(|t| t.actor.tameness > 0) {
            self.offer_line(OfferLine::RepayLoyalty, events);
            self.adjalign_now(-3);
            self.set_intrinsic(Prop::AggravateMonster, FROMOUTSIDE);
            self.offer_negative_valued(highaltar, altaralign, events);
            return;
        }
        let value = self.eval_offering(otmp, altaralign, events);
        let ours = self.hero_alignment();
        if value == 0 {
            // too old; don't give undead or unicorn bonus or penalty
            say(events, Messages::nothing_happens(self.locale));
        } else if value < 0 {
            self.offer_negative_valued(highaltar, altaralign, events);
        } else if altaralign != ours && highaltar {
            self.desecrate_altar(highaltar, amask2align(altaralign) as i8, events);
        } else if altaralign != ours {
            self.offer_different_alignment_altar(otmp, altaralign, events);
        } else {
            self.consume_offering(otmp, events);
            self.earn_favor(value, events);
        }
    }

    /// OK, you get brownie points.
    // C: part of `offer_corpse` (pray.c)
    fn earn_favor(&mut self, value: i32, events: &mut Vec<GameEvent>) {
        if self.gods.ugangr != 0 {
            self.soothe_anger(value, events);
        } else if self.alignment_record < 0 {
            self.adjalign_now(value.min(MAXVALUE).min(-self.alignment_record));
            self.offer_line(OfferLine::PartiallyAbsolved, events);
        } else if self.gods.ublesscnt > 0 {
            self.shorten_prayer_timeout(value, events);
        } else if !self.bestow_artifact(value.clamp(0, 255) as u8, events) {
            self.earn_luck(value, events);
        }
    }

    // C: part of `offer_corpse` (pray.c)
    fn soothe_anger(&mut self, value: i32, events: &mut Vec<GameEvent>) {
        let chaotic = self.hero_alignment() == Alignment::Chaotic;
        let (saved, hallu) = (self.gods.ugangr, self.hallucination());
        let less = value * if chaotic { 2 } else { 3 } / MAXVALUE;
        self.gods.ugangr = (saved - less).max(0);
        if self.gods.ugangr == saved {
            // not satisfied yet
            let line = match hallu {
                true => OfferLine::GodsSeemTall,
                false => OfferLine::Inadequacy,
            };
            self.offer_line(line, events);
            return;
        }
        let wholly = self.gods.ugangr == 0;
        let god = self.align_gname(Some(self.hero_alignment()));
        say(
            events,
            &Messages::god_is_mollified(&god, wholly, hallu, self.locale),
        );
        self.mend_luck(wholly);
    }

    /// Bad luck ends with all of the anger or of the wait, else it is a point less.
    // C: part of `offer_corpse` (pray.c)
    fn mend_luck(&mut self, wholly: bool) {
        match (self.player_luck < 0, wholly) {
            (true, true) => self.player_luck = 0,
            (true, false) => self.change_luck(1),
            _ => {}
        }
    }

    // C: part of `offer_corpse` (pray.c)
    fn shorten_prayer_timeout(&mut self, value: i32, events: &mut Vec<GameEvent>) {
        let chaotic = self.hero_alignment() == Alignment::Chaotic;
        let saved = self.gods.ublesscnt;
        let less = value * if chaotic { 500 } else { 300 } / MAXVALUE;
        self.gods.ublesscnt = (saved - less).max(0);
        if self.gods.ublesscnt == saved {
            return;
        }
        let wholly = self.gods.ublesscnt == 0;
        let line = match (wholly, self.hallucination()) {
            (false, true) => OfferLine::NotLikeYouAndI,
            (false, false) => OfferLine::HopefulFeeling,
            (true, true) => OfferLine::FriedOnions,
            (true, false) => OfferLine::Reconciliation,
        };
        self.offer_line(line, events);
        self.mend_luck(wholly);
    }

    /// Luck, never above the value of the sacrifice, so that a lot of low-valued corpses do not
    /// make the most of it.
    // C: part of `offer_corpse` (pray.c)
    fn earn_luck(&mut self, value: i32, events: &mut Vec<GameEvent>) {
        let orig_luck = self.player_luck;
        let increase = value * LUCKMAX / (MAXVALUE * 2);
        self.change_luck(increase.min(value - orig_luck).max(0));
        self.player_luck = self.player_luck.max(0);
        if self.player_luck != orig_luck {
            let foot = self.body_part(self.player_id, Part::Foot);
            let feet = makeplural(foot);
            let (blind, hallu) = (self.blind(), self.hallucination());
            let line = Messages::four_leaf_clover(blind, hallu, (foot, &feet), self.locale);
            say(events, &line);
        }
    }
}

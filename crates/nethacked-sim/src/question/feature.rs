//! The questions of `dodrink` and `dodip` (potion.c) before the potion: does
//! the hero drink from, or dip into, the fountain, the sink or the water at
//! hand?

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::{energy::NORMAL_SPEED, Reply};
use nethacked_data::mondata::is_swimmer;
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::monnam::y_monnam;
use nethacked_i18n::objnam::{doname, thesimpleoname};
use nethacked_i18n::{DipInto, DrinkFrom, Messages, SinkLine};
use nethacked_types::{Skill, SkillLevel, Tile};
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::question::GetobjOk;
use crate::terrain::damage::ER_DESTROYED;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};
use nethacked_data::ItemKindId as K;

/// What C asks, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FeatureAsked {
    /// `y_n("Drink from the fountain?")`, or from the sink.
    Drink,
    /// `y_n("Drink the water around you?")`.
    DrinkWater,
    /// `y_n("Dip %s into the fountain?")`, the sink or the pool; no `item`
    /// is her hands.
    Dip { item: Option<ItemId> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureQuestion {
    pub prompt: String,
    pub asked: FeatureAsked,
}

/// C `QBUFSZ - sizeof "What do you want to dip into? [...] "`: the room for
/// the object in the question.
// C: part of dodip (potion.c)
const OBJECT_LIMIT: usize =
    128 - (" What do you want to dip into? [abdeghjkmnpqstvwyzBCEFHIKLNOQRTUWXZ#-# or ?*] ".len());

impl FeatureQuestion {
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::YesNo,
            rows: Vec::new(),
            heads: Vec::new(),
            browse: None,
        }
    }
}

impl SimulationWorld {
    /// C `dodrink()` before it asks for the potion: the hero may drink from
    /// where she stands. With `m` before the command nobody asks.
    // C: potion.c dodrink
    pub(crate) fn dodrink_here(&mut self, menu_requested: bool, events: &mut Vec<GameEvent>) {
        if self.strangled() {
            say(events, SinkLine::CantDrink.text(self.locale));
            return;
        }
        if menu_requested {
            return self.no_potion(None, false, events);
        }
        let what = match self.level.get_tile(self.hero_coord()) {
            Tile::Fountain { .. } => Some(DrinkFrom::Fountain),
            Tile::Sink { .. } => Some(DrinkFrom::Sink),
            _ => None,
        };
        match what.filter(|_| self.can_reach_floor(false)) {
            Some(what) => self.ask_feature(
                Messages::drink_from(what, self.locale).into(),
                FeatureAsked::Drink,
            ),
            None => self.drink_water_around(false, events),
        }
    }

    /// The question of a hero under water, else the end of `dodrink`'s
    /// questions; `extra` is C's `drink_ok_extra`.
    // C: part of `dodrink` (potion.c)
    fn drink_water_around(&mut self, extra: bool, events: &mut Vec<GameEvent>) {
        if self.plight.uinwater && !self.plight.uswallow {
            self.ask_feature(
                Messages::drink_from(DrinkFrom::Water, self.locale).into(),
                FeatureAsked::DrinkWater,
            );
        } else {
            self.no_potion(None, extra, events);
        }
    }

    /// `getobj("drink", drink_ok)`, or of the word "dip %s into" with the
    /// name `dip`, of a hero without a potion. With one the frontend asks
    /// which.
    // C: potion.c dodrink
    fn no_potion(&mut self, dip: Option<&str>, extra: bool, events: &mut Vec<GameEvent>) {
        let potion = |id: &ItemId| self.drink_ok(Some(*id)) == GetobjOk::Suggest;
        if self.invent().iter().any(potion) {
            return;
        }
        let line = match (dip, extra) {
            (Some(obuf), _) => Messages::nothing_to_dip_into(obuf, extra, self.locale),
            (None, true) => Messages::nothing_else_to("drink", self.locale),
            (None, false) => Messages::nothing_to("drink", self.locale),
        };
        say(events, &line);
    }

    /// C `dodip()` before it asks for the potion: the hero may dip `item`,
    /// or her hands, into where she stands.
    // C: part of dodip (potion.c)
    pub(crate) fn dodip_here(
        &mut self,
        item: Option<ItemId>,
        menu_requested: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let obuf = self.dip_name(item);
        let here = self.hero_coord();
        let what = match self.level.get_tile(here) {
            Tile::Fountain { .. } => Some(DipInto::Fountain),
            Tile::Sink { .. } => Some(DipInto::Sink),
            _ if self.is_pool(here) => Some(DipInto::Pool(self.waterbody_name(here))),
            _ => None,
        };
        let asks = !menu_requested && self.can_reach_floor(false);
        match what.filter(|_| asks) {
            Some(what) => self.ask_feature(
                Messages::dip_into(&obuf, what, self.locale),
                FeatureAsked::Dip { item },
            ),
            None => self.no_potion(Some(&obuf), false, events),
        }
    }

    /// `short_oname(obj, doname, thesimpleoname, ...)`: the object in the
    /// questions of `dodip`.
    pub(crate) fn dip_name(&mut self, item: Option<ItemId>) -> String {
        let Some(item) = item else {
            let hands = makeplural(self.body_part(self.player_id, Part::Hand));
            return Messages::your_hands(&hands, self.locale);
        };
        self.short_oname_observe(item, &doname, Some(&thesimpleoname), OBJECT_LIMIT)
    }

    /// `dodip`'s word for its second `getobj`: "dip a dagger into".
    // C: part of dodip (potion.c)
    pub fn dip_into_verb(&mut self, item_index: Option<usize>) -> String {
        let item = item_index.and_then(|i| self.invent().get(i).copied());
        let obuf = self.dip_name(item);
        Messages::dip_what_into(&obuf, self.locale)
    }

    fn ask_feature(&mut self, prompt: String, asked: FeatureAsked) {
        self.pending = Some(PendingQuestion::Feature(FeatureQuestion { prompt, asked }));
    }

    /// The answer: yes takes a move, no leads to the potion.
    // C: potion.c dodrink
    // C: part of dodip (potion.c)
    pub(crate) fn answer_feature(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Feature(q)) = self.pending.take() else {
            return events;
        };
        let yes = match reply {
            Reply::Yes => true,
            Reply::No | Reply::Quit => false,
            _ => {
                say(&mut events, &q.prompt);
                self.pending = Some(PendingQuestion::Feature(q));
                return events;
            }
        };
        if yes {
            match q.asked {
                FeatureAsked::Drink => match self.level.get_tile(self.hero_coord()) {
                    Tile::Sink { .. } => self.drinksink(&mut events),
                    _ => self.drinkfountain(&mut events),
                },
                FeatureAsked::DrinkWater => {
                    say(&mut events, SinkLine::WhatLives.text(self.locale));
                }
                FeatureAsked::Dip { item } => self.dip_here(item, &mut events),
            }
            if !self.wish_is_asked() {
                self.scheduler.hero_act(NORMAL_SPEED);
            }
            return events;
        }
        match q.asked {
            FeatureAsked::Drink => self.drink_water_around(true, &mut events),
            FeatureAsked::DrinkWater => self.no_potion(None, true, &mut events),
            FeatureAsked::Dip { item } => {
                let obuf = self.dip_name(item);
                self.no_potion(Some(&obuf), true, &mut events);
            }
        }
        events
    }

    /// The hero dips `obj` into the fountain, the sink or the pool.
    // C: potion.c dodip
    fn dip_here(&mut self, obj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        if let Some(obj) = obj {
            let Some(item) = self.arena.items.get_mut(obj) else {
                return;
            };
            item.obj.pickup_prev = false;
        }
        let here = self.hero_coord();
        match self.level.get_tile(here) {
            Tile::Fountain { .. } => return self.dipfountain(obj, events),
            Tile::Sink { .. } => return self.dipsink(obj, events),
            _ => {}
        }
        if self.levitation() {
            let pool = self.waterbody_name(here).en();
            return self.floating_above(pool, events);
        }
        let steed = self.usteed().filter(|&steed| {
            let swims = self.mdat(steed).is_some_and(is_swimmer);
            !swims && self.hero.skills.level(Skill::Riding) < SkillLevel::Basic
        });
        if let Some(steed) = steed {
            return self.rider_cant_reach(steed, events);
        }
        match obj.filter(|_| self.worn.uarmg != obj) {
            None => {
                self.wash_hands(events);
            }
            Some(obj) => {
                let acid = self.otyp(obj) == Some(K::POT_ACID);
                if self.water_damage(Some(obj), None, true, events) != ER_DESTROYED && acid {
                    self.useup(obj);
                }
            }
        }
    }

    // C: steed.c rider_cant_reach
    fn rider_cant_reach(&mut self, steed: ActorId, events: &mut Vec<GameEvent>) {
        let steed = y_monnam(&self.monster_view(steed), self.locale);
        say(events, &Messages::rider_cant_reach(&steed, self.locale));
    }
}

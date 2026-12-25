//! Detecting gold and food (C `detect.c` `gold_detect`, `food_detect`), and
//! the scrolls of both (C `read.c`).

use nethacked_arena::{ActorId, ItemId, ItemRecord};
use nethacked_data::{Material, MonsterSpeciesId as M};
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::monnam::{x_monnam, Article, SUPPRESS_SADDLE};
use nethacked_i18n::{BrowseGoal, FoodSense, GoldLack, Messages};
use nethacked_types::{Buc, Coord, ItemClass};

use super::objects::{Mapping, Stale};
use super::{TER_DETECT, TER_MON, TER_OBJ};
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mturn::swap::tame;
use crate::scroll::Reading;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// What a detection came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Detected {
    /// C returns 0; `known` is `gk.known`.
    Something { known: bool },
    /// C returns 1: the caller's object is used up by `strange_feeling` of
    /// this line.
    Nothing(String),
    /// As [`Self::Nothing`], and a beginner reads the line too.
    NothingPlain(String),
}

impl SimulationWorld {
    /// A confused hero or a cursed scroll finds the traps.
    // C: read.c seffect_gold_detection
    pub(crate) fn seffect_gold_detection(
        &mut self,
        id: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Reading {
        let sobj = self.arena.items[id].clone();
        let traps = self.confusion() || sobj.buc == Buc::Cursed;
        let detected = match traps {
            true => self.trap_detect(sobj.buc == Buc::Cursed, events),
            false => self.gold_detect(&sobj, events),
        };
        self.detected_by_reading(id, detected, events)
    }

    // C: read.c seffect_food_detection
    pub(crate) fn seffect_food_detection(
        &mut self,
        id: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Reading {
        let sobj = self.arena.items[id].clone();
        let detected = self.food_detect(&sobj, events);
        self.detected_by_reading(id, detected, events)
    }

    /// The scroll that found nothing is gone.
    // C: part of potion.c strange_feeling
    fn detected_by_reading(
        &mut self,
        id: ItemId,
        detected: Detected,
        events: &mut Vec<GameEvent>,
    ) -> Reading {
        match detected {
            Detected::Something { known } => Reading::Done { known },
            Detected::Nothing(line) => self.strange_reading(id, &line, events),
            Detected::NothingPlain(line) => {
                say(events, &line);
                let scroll = self.arena.items[id].clone();
                self.trycall_used(&scroll);
                self.useup(id);
                Reading::Gone
            }
        }
    }

    /// The gold `mon` carries, or what a blessed scroll finds of gold.
    // C: part of detect.c gold_detect
    fn golden_in(&self, objs: Vec<ItemId>, blessed: bool) -> Option<ItemId> {
        let find = |obj| {
            let golden = blessed.then(|| self.o_material(obj, Material::Gold));
            golden.flatten().or_else(|| self.o_in(obj, ItemClass::Coin))
        };
        objs.into_iter().find_map(find)
    }

    /// Coins in its pack, or it is of gold.
    // C: part of detect.c gold_detect
    fn has_plain_gold(&self, mon: ActorId) -> bool {
        let golem = self.mdat(mon).and_then(|d| d.id) == Some(M::GOLD_GOLEM);
        golem || self.findgold(mon).is_some()
    }

    /// Whether there is gold elsewhere than under the hero, there, and on her
    /// steed.
    // C: part of detect.c gold_detect
    fn where_is_gold(&self, blessed: bool) -> (bool, bool, bool) {
        let (mut here, mut steedgold) = (false, false);
        for (mon, _) in self.detectable_monsters() {
            let gold =
                self.has_plain_gold(mon) || self.golden_in(self.minvent(mon), blessed).is_some();
            if gold && self.usteed() != Some(mon) {
                return (true, here, steedgold);
            }
            steedgold |= gold;
        }
        for (obj, at) in self.floor_objects() {
            if self.golden_in(vec![obj], blessed).is_some() {
                if at != self.hero_coord() {
                    return (true, here, steedgold);
                }
                here = true;
            }
        }
        (false, here, steedgold)
    }

    /// Looks for gold, on the floor or in monsters' possession.
    // C: detect.c gold_detect
    fn gold_detect(&mut self, sobj: &ItemRecord, events: &mut Vec<GameEvent>) -> Detected {
        let blessed = sobj.buc == Buc::Blessed;
        let stale = self.clear_stale_map(match blessed {
            true => Stale::Golden,
            false => Stale::Class(ItemClass::Coin),
        });
        let (elsewhere, here, steedgold) = self.where_is_gold(blessed);
        if !elsewhere {
            if !(stale || here) {
                return Detected::Nothing(self.no_gold_line(steedgold));
            }
            // only under me - no separate display required
            let feet = makeplural(self.body_part(self.player_id, Part::Foot));
            say(events, &Messages::gold_between_your(&feet, self.locale));
            return Detected::Something { known: true };
        }
        let _ = self.unconstrain_map();
        let mut map = Mapping::default();
        for (obj, at) in self.floor_objects() {
            if let Some(gold) = self.golden_in(vec![obj], blessed) {
                self.map_found(at, gold, &mut map);
            }
        }
        for (mon, at) in self.detectable_monsters() {
            if self.has_plain_gold(mon) {
                self.map_monsters_gold(at, &mut map);
            } else if let Some(gold) = self.golden_in(self.minvent(mon), blessed) {
                self.map_found(at, gold, &mut map);
            }
        }
        let feel = self.you_feel();
        say(events, &Messages::greedy_and_sense_gold(feel, self.locale));
        self.exercise(Attr::Wis, true, events);
        self.browse_found(map, TER_OBJ, BrowseGoal::Gold);
        Detected::Something { known: true }
    }

    /// `browse_map` of what a detection found: the hero shows too, unless
    /// something was found on her square.
    // C: part of detect.c gold_detect, food_detect, object_detect
    pub(super) fn browse_found(&mut self, map: Mapping, layer: u32, goal: BrowseGoal) {
        let mut view = map.view;
        let hero = if map.here { 0 } else { TER_MON };
        view.ter_typ = TER_DETECT | layer | hero;
        self.browse_map(view, goal.text(self.locale));
        self.map_redisplay();
    }

    /// The message is adjusted if you have gold in your inventory.
    // C: part of detect.c gold_detect
    fn no_gold_line(&mut self, steedgold: bool) -> String {
        let golem = self.youmonst_data().and_then(|d| d.id) == Some(M::GOLD_GOLEM);
        if golem {
            let money = self.currency(2);
            return Messages::gold_lack(&GoldLack::LikeAMillion(&money), self.locale);
        }
        if self.money_cnt() != 0 || self.hidden_gold(true) != 0 {
            return Messages::gold_lack(&GoldLack::Worried, self.locale);
        }
        let Some(steed) = self.usteed().filter(|_| steedgold) else {
            return Messages::gold_lack(&GoldLack::Poor, self.locale);
        };
        let article = match tame(&self.arena.actors[steed]) {
            true => Article::Your,
            false => Article::The,
        };
        let view = self.monster_view(steed);
        let who = x_monnam(&view, article, None, SUPPRESS_SADDLE, false, self.locale);
        Messages::gold_lack(&GoldLack::Interested(&who), self.locale)
    }

    /// Looks for food; a confused hero or a cursed scroll finds potions.
    // `sobj` is never null: only seffect_food_detection calls it
    // C: detect.c food_detect
    fn food_detect(&mut self, sobj: &ItemRecord, events: &mut Vec<GameEvent>) -> Detected {
        let confused = self.confusion() || sobj.buc == Buc::Cursed;
        let blessed = sobj.buc == Buc::Blessed;
        let oclass = match confused {
            true => ItemClass::Potion,
            false => ItemClass::Food,
        };
        let stale = self.clear_stale_map(Stale::Class(oclass));
        let found = self.found_of_class(oclass);
        let here = self.hero_coord();
        let nose = self.body_part(self.player_id, Part::Nose);
        let loc = self.locale;
        if found.is_empty() && !stale {
            let tingles = blessed && !self.hero.uedibility;
            let line = Messages::nose_twitches(nose, tingles, loc);
            self.hero.uedibility |= tingles;
            return match tingles {
                true => Detected::NothingPlain(line),
                false => Detected::Nothing(line),
            };
        }
        if found.iter().all(|(_, at)| *at == here) {
            let how = match found.is_empty() {
                true => FoodSense::Lack,
                false => FoodSense::Smell,
            };
            say(events, &Messages::food_nearby(how, confused, loc));
            if blessed && !self.hero.uedibility {
                say(events, &Messages::nose_starts_to_tingle(nose, loc));
            }
            self.hero.uedibility |= blessed;
            let known = !found.is_empty() || !confused;
            return Detected::Something { known };
        }
        let _ = self.unconstrain_map();
        let mut map = Mapping::default();
        for (obj, at) in found {
            self.map_found(at, obj, &mut map);
        }
        let tingle = blessed.then_some(self.hero.uedibility);
        self.hero.uedibility |= blessed;
        say(events, &Messages::nose_smells(nose, tingle, confused, loc));
        self.exercise(Attr::Wis, true, events);
        self.browse_found(map, TER_OBJ, BrowseGoal::Food);
        Detected::Something { known: true }
    }

    /// The objects of a class on the floor, then the first that each monster
    /// carries, each at its square.
    // C: part of detect.c food_detect
    fn found_of_class(&self, oclass: ItemClass) -> Vec<(ItemId, Coord)> {
        let floor = self.floor_objects().into_iter();
        let mut found: Vec<_> = floor
            .filter_map(|(obj, at)| Some((self.o_in(obj, oclass)?, at)))
            .collect();
        for (mon, at) in self.detectable_monsters() {
            let mut pack = self.minvent(mon).into_iter();
            found.extend(
                pack.find_map(|obj| self.o_in(obj, oclass))
                    .map(|obj| (obj, at)),
            );
        }
        found
    }
}

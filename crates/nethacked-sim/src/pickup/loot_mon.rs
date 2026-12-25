//! `#loot` towards a direction: the saddle of a monster (C pickup.c
//! `loot_mon`), and what a confused hero does (`reverse_loot`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::Reply;
use nethacked_data::mondata::nolimbs;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::monnam::{mon_nam, x_monnam, Article, SUPPRESS_SADDLE};
use nethacked_i18n::{CannotLoot, LootAt, LootBack, Messages, SaddleLine};
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::monmove::isok;
use crate::props::effects::dist2;
use crate::question::{Aim, ItemsAsk};
use crate::world::{say, SimulationWorld};

/// What came of `loot_mon`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LootMon {
    Asked,
    /// Whether it took time.
    Done(bool),
}

impl SimulationWorld {
    /// C `mon_beside(x, y)`: whether a monster is on her square or next to it.
    // C: pickup.c mon_beside
    fn mon_beside(&self, at: Coord) -> bool {
        let around = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j)));
        let mut near = around.filter_map(|(i, j)| isok(at.x as i32 + i, at.y as i32 + j));
        near.any(|c| self.m_at(c).is_some())
    }

    /// `doloot_core` where she looted no container: it asks for a direction
    /// if there is a monster near.
    // not modelled: `iflags.menu_requested`, `m` before `#loot`, for which
    // the command has no word (M8)
    // C: part of pickup.c doloot_core
    pub(super) fn loot_beside(&mut self, events: &mut Vec<GameEvent>) {
        if !self.mon_beside(self.hero_coord()) {
            return self.cannot_loot(CannotLoot::NothingHere, events);
        }
        let [prompt, _] = Messages::loot_where(self.locale);
        self.ask_aim(prompt.into(), None, Aim::Loot);
    }

    fn loot_says(&self, line: LootAt, events: &mut Vec<GameEvent>) {
        say(events, &Messages::loot_at(line, self.locale));
    }

    /// `doloot_core` after its direction: whether it took time. A question
    /// about a saddle keeps the time for its answer.
    // C: part of pickup.c doloot_core
    pub(crate) fn loot_aimed(
        &mut self,
        dir: Option<(i32, i32, i32)>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let here = self.hero_coord();
        let [_, invalid] = Messages::loot_where(self.locale);
        let way = dir.map(|d| (d.0, d.1));
        let Some(cc) = self.get_adjacent_loc(way, Some(invalid), here, events) else {
            return false;
        };
        if cc == here && self.container_at(cc) {
            self.loot_containers(events);
            return false; // it takes its own time
        }
        if dir.is_some_and(|d| d.2 < 0) {
            self.loot_says(LootAt::Ceiling(self.ceiling(cc)), events);
            return true;
        }
        let mtmp = self.m_at(cc);
        match mtmp.map(|m| self.loot_mon(m, events)) {
            Some(LootMon::Asked) => false,
            Some(LootMon::Done(true)) => true,
            _ => self.looted_no_mon(cc, mtmp, false, events),
        }
    }

    /// The end of `doloot_core` at `cc` where she took nothing from a
    /// monster; `asked`: whether she was asked about its saddle.
    // C: part of pickup.c doloot_core
    fn looted_no_mon(
        &mut self,
        cc: Coord,
        mtmp: Option<ActorId>,
        asked: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let here = cc == self.hero_coord();
        if here || !self.container_at(cc) {
            self.loot_says(LootAt::Nothing { other: asked, here }, events);
        } else if let Some(mtmp) = mtmp {
            let who = mon_nam(&self.monster_view(mtmp), self.locale);
            let line = LootAt::InTheWay {
                other: asked,
                who: &who,
            };
            self.loot_says(line, events);
        } else {
            self.loot_says(LootAt::NotAtContainer, events);
        }
        // an impaired direction always uses a turn
        self.confusion() || self.stunned()
    }

    /// C `loot_mon(mtmp, passed_info, prev_loot)`: she is asked about its
    /// saddle.
    // C: pickup.c loot_mon
    fn loot_mon(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> LootMon {
        if self.which_armor(mon, WornMask::W_SADDLE).is_some() {
            let who = self.loot_saddle_of(mon);
            let prompt = Messages::saddle_line(SaddleLine::AskRemove(&who), self.locale);
            self.ask_items(ItemsAsk::RemoveSaddle { mon }, prompt, Vec::new());
            return LootMon::Asked;
        }
        if !self.plight.uswallow {
            return LootMon::Done(false);
        }
        // the things in a swallower's stomach; `pickup` takes its own time
        self.dopickup(events);
        LootMon::Asked
    }

    /// C `x_monnam(mtmp, ARTICLE_THE, (char *) 0, SUPPRESS_SADDLE, FALSE)`.
    fn loot_saddle_of(&mut self, mon: ActorId) -> String {
        let view = self.monster_view(mon);
        x_monnam(
            &view,
            Article::The,
            None,
            SUPPRESS_SADDLE,
            false,
            self.locale,
        )
    }

    /// `loot_mon` with the answer to its question, and the rest of
    /// `doloot_core`.
    // C: pickup.c loot_mon, doloot_core
    pub(crate) fn loot_mon_answered(
        &mut self,
        mon: ActorId,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) {
        let saddle = self.which_armor(mon, WornMask::W_SADDLE);
        let took = match saddle.filter(|_| *reply == Reply::Yes) {
            Some(saddle) => self.takes_saddle_off(mon, saddle, events),
            None => false,
        };
        let at = self.arena.actors[mon].coord;
        let took = took || self.looted_no_mon(at, Some(mon), true, events);
        self.command_time(took);
    }

    // C: part of pickup.c loot_mon
    fn takes_saddle_off(
        &mut self,
        mon: ActorId,
        saddle: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        if self.youmonst_data().is_some_and(nolimbs) {
            say(events, &Messages::saddle_line(SaddleLine::NoLimbs, loc));
            return false;
        }
        if self.is_cursed(saddle) {
            let who = self.loot_saddle_of(mon);
            say(
                events,
                &Messages::saddle_line(SaddleLine::StuckTo(&who), loc),
            );
            return true; // the attempt costs you time
        }
        self.extract_from_minvent(mon, saddle, true, false, events);
        let what = self.thesimpleoname(saddle);
        let who = mon_nam(&self.monster_view(mon), loc);
        say(
            events,
            &Messages::saddle_line(SaddleLine::TakenOff(&what, &who), loc),
        );
        let drop = Messages::you_drop_one(&self.doname_observe(saddle), loc);
        self.hold_another_object(saddle, Some(drop), None, events);
        self.rnd(3); // C's `timepassed`, of which only "some" counts
        true
    }

    /// C `reverse_loot()`: `#loot` while confused may find a thing of her
    /// own, or put gold down.
    // C: pickup.c reverse_loot
    pub(super) fn reverse_loot(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.rn2(3) == 0 {
            return self.finds_old_loot(events);
        }
        // find a money object to mess with
        let quan = self.player_gold;
        if quan == 0 {
            return false;
        }
        let contribution = (u64::from(self.rnd(5)) * u64::from(quan)).div_ceil(5) as u32;
        let goldob = self.purse_coins(contribution.min(quan));
        let here = self.hero_coord();
        let Tile::Throne { looted } = *self.level.get_tile(here) else {
            self.dropx(goldob, events);
            // the dropped gold might have fallen to lower level
            if self.sobj_at(K::GOLD_PIECE, here) {
                say(events, Messages::loot_back(LootBack::LootHere, self.locale));
            }
            return true;
        };
        if let Some(coffers) = self.throne_coffers(here) {
            self.pays_the_debt(coffers, goldob, events);
            return true;
        }
        let court = match looted {
            true => None,
            false => {
                let species = self.courtmon();
                self.makemon(species, Some(here), MmFlags::NONE, events)
            }
        };
        if let Some(mon) = court {
            self.add_to_minv(mon, goldob, events);
            say(
                events,
                Messages::loot_back(LootBack::Exchequer, self.locale),
            );
            if self.rn2(10) == 0 {
                self.level.set_tile(here, Tile::Throne { looted: true });
            }
        } else {
            let gold = self.doname_observe(goldob);
            say(events, &Messages::you_drop_one(&gold, self.locale));
            self.dropx(goldob, events);
        }
        true
    }

    // C: part of pickup.c reverse_loot
    fn finds_old_loot(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let prefix = Some(Messages::you_find_old_loot(self.locale));
        // the purse is C's first object; n objects: 1/(n+1) chance per
        // object, 1/(n+1) to fall off the end
        let purse = self.player_gold > 0;
        let pack = self.invent();
        let first = purse.then_some(None);
        let all = first.into_iter().chain(pack.into_iter().map(Some));
        let all: Vec<Option<ItemId>> = all.collect();
        for (i, otmp) in all.iter().enumerate() {
            if self.rn2((all.len() - i) as u32 + 1) != 0 {
                continue;
            }
            let line = match *otmp {
                Some(otmp) => self.prinv(prefix, otmp, None, 0),
                None => self.prinv_gold(prefix, self.player_gold),
            };
            say(events, &line);
            return true;
        }
        false
    }

    /// The original coffers of the throne room, else the nearest chest.
    // C: part of pickup.c reverse_loot
    fn throne_coffers(&self, here: Coord) -> Option<ItemId> {
        let mut chests = self.fobj();
        chests.retain(|&(o, _)| self.otyp(o) == Some(K::CHEST));
        let court = |&&(o, _): &&(ItemId, Coord)| self.arena.items[o].enchantment == 2;
        let nearest = || chests.iter().min_by_key(|(_, c)| dist2(here, *c));
        let found = chests.iter().find(court).or_else(nearest);
        found.map(|&(o, _)| o)
    }

    // C: part of pickup.c reverse_loot
    fn pays_the_debt(&mut self, coffers: ItemId, gold: ItemId, events: &mut Vec<GameEvent>) {
        let words = Messages::loot_back(LootBack::Debt, self.locale);
        say(events, &Messages::verbalize(words, self.locale));
        self.add_to_container(coffers, gold);
        self.set_own_weight(coffers);
        self.arena.items[coffers].obj.cknown = false;
        if !self.arena.items[coffers].locked {
            let dummy = self.plain_record(K::SPE_WIZARD_LOCK);
            let boxdummy = self.arena.spawn_item(dummy);
            self.boxlock(coffers, boxdummy, events);
            self.arena.items.remove(boxdummy);
        }
    }
}

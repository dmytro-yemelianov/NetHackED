//! `#loot` (C pickup.c `doloot`): the containers underfoot, one after another,
//! and `use_container` up to its question. What the hero does with an open one
//! is in `loot_moves.rs`.

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::nolimbs;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{CannotLoot, Messages};
use nethacked_types::{Coord, Tile};

use crate::end::Killer;
use crate::events::GameEvent;
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::identify::is_container;
use crate::invent::INVLET_BASIC;
use crate::question::{LootQuestion, LootRun, LootStage, PendingQuestion, QuestionRow};
use crate::trap::parts::Part;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// What came of one container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Looted {
    /// A question waits; its answer goes on.
    Asked,
    /// On to the next; whether it took time.
    Next(bool),
    /// C `ga.abort_looting`; whether it took time.
    Abort(bool),
}

impl SimulationWorld {
    /// C `doloot()`.
    // not modelled: reverse_loot of a confused hero, which finds nothing here (M8)
    // C: pickup.c doloot, doloot_core
    pub(crate) fn doloot(&mut self, events: &mut Vec<GameEvent>) {
        if self.check_capacity(events) {
            return; // "Can't do that while carrying so much stuff."
        }
        if self.hero_nohands() {
            return self.cannot_loot(CannotLoot::NoHands, events);
        }
        if self.hero.afflictions.transient.confused > 0 {
            let _ = self.rn2(6);
            if self.rn2(2) != 0 {
                self.cannot_loot(CannotLoot::Confused, events);
                return self.scheduler.hero_act(NORMAL_SPEED);
            }
        }
        let here = self.hero_coord();
        let conts = self.containers_at(here);
        if conts.is_empty() {
            if matches!(self.level.get_tile(here), Tile::Grave { .. }) {
                self.cannot_loot(CannotLoot::Grave, events);
            }
            return self.loot_beside(events);
        }
        self.loot_containers(here, conts, events);
    }

    /// `doloot_core`: `conts` lie on `here`, her square.
    // C: pickup.c doloot_core
    pub(super) fn loot_containers(
        &mut self,
        here: Coord,
        conts: Vec<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.able_to_loot(here, true, events) {
            return;
        }
        // if blind and without gloves, attempting to #loot at the location of
        // a cockatrice corpse is fatal before asking
        let pile = self.arena.items_at_floor(here);
        let corpse = |o: &ItemId| self.otyp(*o) == Some(K::CORPSE);
        let felt = (pile.into_iter()).find(|o| corpse(o) && self.will_feel_cockatrice(*o, false));
        if let Some(corpse) = felt {
            self.feel_cockatrice(corpse, false, events);
            return self.scheduler.hero_act(NORMAL_SPEED);
        }
        self.moveloop.loot_reset_justpicked = true;
        if conts.len() > 1 {
            return self.ask_which(conts);
        }
        self.loot_next(conts, false, events);
    }

    /// The containers on the floor of `at`.
    pub(super) fn containers_at(&self, at: Coord) -> Vec<ItemId> {
        let mut conts = self.arena.items_at_floor(at);
        conts.retain(|&o| self.otyp(o).is_some_and(is_container));
        conts
    }

    /// Whether a container lies underfoot that the hero has seen.
    pub fn container_here(&self) -> bool {
        let here = self.arena.items_at_floor(self.hero_coord());
        let seen = |o: &ItemId| self.arena.items[*o].obj.dknown;
        here.iter()
            .any(|o| seen(o) && self.otyp(*o).is_some_and(is_container))
    }

    /// The container the hero is asked about (C `gc.current_container`).
    pub fn looted(&self) -> Option<ItemId> {
        match &self.pending {
            Some(PendingQuestion::Loot(q)) => match &q.stage {
                LootStage::Which(_) | LootStage::Saddle(_) => None,
                LootStage::Do(run) | LootStage::Step(run) => Some(run.container),
            },
            _ => None,
        }
    }

    pub(super) fn cannot_loot(&self, why: CannotLoot, events: &mut Vec<GameEvent>) {
        let hand = self.body_part(self.player_id, Part::Hand);
        say(events, &Messages::cannot_loot(why, hand, self.locale));
    }

    /// C `able_to_loot(x, y, looting)`; else she tips.
    // not modelled: an unskilled rider's line (M7)
    // C: pickup.c able_to_loot
    pub(super) fn able_to_loot(
        &mut self,
        at: Coord,
        looting: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if !self.can_reach_floor_here() {
            self.cant_reach_floor_line(events);
            return false;
        }
        let tile = self.level.get_tile(at);
        let sunk = tile.is_pool() && (looting || !self.plight.uinwater);
        let why = if sunk || tile.is_lava() {
            let lava = tile.is_lava();
            CannotLoot::Deep { lava }
        } else if self.youmonst_data().is_some_and(nolimbs) {
            CannotLoot::NoLimbs
        } else if looting && !self.freehand() {
            CannotLoot::NoFreeHand
        } else {
            return true;
        };
        self.cannot_loot(why, events);
        false
    }

    /// `doloot_core`'s menu of several containers.
    // C: pickup.c doloot_core
    fn ask_which(&mut self, conts: Vec<ItemId>) {
        let letters = (b'a'..=b'z').chain(b'A'..=b'Z').cycle().map(char::from);
        let named = conts.iter().zip(letters).take(INVLET_BASIC);
        let rows = named.map(|(&item, letter)| QuestionRow {
            item,
            letter,
            text: self.doname_observe(item),
        });
        self.pending = Some(PendingQuestion::Loot(LootQuestion {
            rows: rows.collect(),
            prompt: Messages::loot_which(self.locale).into(),
            stage: LootStage::Which(conts),
        }));
    }

    /// `doloot_core`'s loop from the first of `conts`, and the time it all
    /// takes; `took`: some of it is spent.
    // C: pickup.c doloot_core
    pub(super) fn loot_next(
        &mut self,
        conts: Vec<ItemId>,
        mut took: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let mut conts = conts.into_iter();
        while let Some(cobj) = conts.next() {
            if !self.arena.items.contains_key(cobj) {
                continue;
            }
            match self.do_loot_cont(cobj, conts.as_slice(), took, events) {
                Looted::Asked => return,
                Looted::Next(time) => took |= time,
                Looted::Abort(time) => {
                    took |= time;
                    break;
                }
            }
        }
        self.loot_done(took, events);
    }

    /// The end of the command.
    pub(super) fn loot_done(&mut self, took: bool, events: &mut Vec<GameEvent>) {
        self.moveloop.loot_reset_justpicked = false;
        if self.ending.game.is_some() {
            return;
        }
        self.encumber_msg(events); // C: allmain.c moveloop_core
        if took {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }

    /// C `do_loot_cont(&cobj, cindex, ccount)`; `more` are the ones after it.
    // not modelled: autounlock's untrap and force, as in `pick_lock`; the
    // containers after a locked one, which its question forgets (M8)
    // C: pickup.c do_loot_cont
    fn do_loot_cont(
        &mut self,
        cobj: ItemId,
        more: &[ItemId],
        took: bool,
        events: &mut Vec<GameEvent>,
    ) -> Looted {
        let loc = self.locale;
        if self.arena.items[cobj].locked {
            let (name, known) = (self.xname_observe(cobj), self.arena.items[cobj].obj.lknown);
            say(events, &Messages::container_locked(&name, known, loc));
            self.arena.items[cobj].obj.lknown = true;
            let Some(tool) = self.autokey(true) else {
                return Looted::Next(false);
            };
            let time = self.pick_lock(tool, self.hero_coord(), Some(cobj), events) != 0;
            return match self.pending {
                Some(_) => Looted::Asked,
                None => Looted::Next(time),
            };
        }
        self.arena.items[cobj].obj.lknown = true;
        if self.otyp(cobj) == Some(K::BAG_OF_TRICKS) {
            let name = self.xname_observe(cobj);
            say(events, &Messages::you_open_container(&name, true, loc));
            say(events, Messages::bag_bites(loc));
            let tmp = self.rnd(10) as i32;
            let tmp = maybe_half_phys(tmp, self.half_physical_damage());
            if !self.losehp(tmp, Killer::an("carnivorous bag"), events) {
                self.makeknown(K::BAG_OF_TRICKS);
            }
            return Looted::Abort(true);
        }
        self.use_container(cobj, false, more.to_vec(), took, events)
    }

    /// C `use_container(&obj, held, more_containers)` of a container the hero
    /// applies.
    // C: apply.c doapply
    pub(crate) fn apply_container(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        match self.use_container(obj, true, Vec::new(), false, events) {
            Looted::Asked => {}
            Looted::Next(took) | Looted::Abort(took) => self.loot_done(took, events),
        }
    }

    /// C `u_handsy()`: she has a hand, and it is free; else her line.
    // C: pickup.c u_handsy
    pub(super) fn u_handsy(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let why = if self.hero_nohands() {
            CannotLoot::NoHands
        } else if !self.freehand() {
            CannotLoot::HandsFull
        } else {
            return true;
        };
        self.cannot_loot(why, events);
        false
    }

    /// C `use_container(&obj, held, more_containers)` up to its question.
    // not modelled: observe_quantum_cat and its SchroedingersBox (M7)
    // C: pickup.c use_container
    fn use_container(
        &mut self,
        obj: ItemId,
        held: bool,
        more: Vec<ItemId>,
        took: bool,
        events: &mut Vec<GameEvent>,
    ) -> Looted {
        let loc = self.locale;
        if !self.u_handsy(events) {
            return Looted::Next(false);
        }
        self.arena.items[obj].obj.lknown = true;
        if self.arena.items[obj].locked {
            // `do_loot_cont` has dealt with one on the floor
            let who = self.tobjnam_observe(obj, Some("are"));
            for line in Messages::held_container_locked(&who, loc) {
                say(events, &line);
            }
            return Looted::Next(false);
        }
        if self.arena.items[obj].trapped {
            if held {
                let name = self.xname_observe(obj);
                say(events, &Messages::you_open_container(&name, false, loc));
            }
            let _ = self.chest_trap(obj, Part::Hand, false, events);
            // even if the trap fails, you've used up this turn
            if !self.hero_helpless() && self.ending.game.is_none() {
                self.nomul_helpless(1, NoMoveMsg::Silent, MultiReason::OpeningAContainer);
            }
            return Looted::Abort(true);
        }
        let item = &self.arena.items[obj];
        let changed = item.is_bag_of_holding && item.buc.is_cursed() && self.has_contents(obj);
        let mut run = LootRun {
            container: obj,
            more,
            changed,
            used: false,
            took,
            steps: Vec::new(),
        };
        let loss = match changed {
            true => self.boh_loss(obj, held, events),
            false => 0,
        };
        if loss != 0 {
            run.used = true;
            let unit = self.currency(loss);
            say(events, &Messages::owe_for_lost(loss, &unit, loc));
        }
        self.ask_loot(run, events)
    }

    /// C `boh_loss(container, held)`: each thing in a cursed bag of holding is
    /// gone one time in thirteen; what the hero owes for them.
    // C: pickup.c boh_loss, is_boh_item_gone
    fn boh_loss(&mut self, bag: ItemId, held: bool, events: &mut Vec<GameEvent>) -> i64 {
        let mut loss = 0;
        for item in self.arena.items_in_container(bag) {
            if self.rn2(13) != 0 {
                continue; // is_boh_item_gone
            }
            self.extract_self(item);
            loss += self.mbag_item_gone(held, item, events);
        }
        loss
    }

    /// C `mbag_item_gone(held, item, FALSE)`: `item` is gone; what she owes.
    // C: pickup.c mbag_item_gone
    pub(super) fn mbag_item_gone(
        &mut self,
        held: bool,
        item: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> i64 {
        let seen = self.arena.items[item].obj.dknown;
        let (name, plural) = (self.doname_observe(item), self.is_plural(item));
        let line = Messages::bag_item_gone(&name, plural, seen, self.blind(), self.locale);
        say(events, &line);
        let mut loss = 0;
        let here = self.hero_coord();
        let shkp = self.shop_keeper(self.hero_rooms.ushops[0]);
        if let Some(shkp) = shkp.filter(|_| self.hero_rooms.ushops[0] != 0) {
            let owed = match held {
                true => self.arena.items[item].obj.unpaid,
                false => self.costly_spot(here),
            };
            if owed {
                let peaceful = self.arena.actors[shkp].is_peaceful;
                loss = self.stolen_value(item, here, peaceful, true, events);
            }
        }
        self.obfree(item);
        loss
    }
}

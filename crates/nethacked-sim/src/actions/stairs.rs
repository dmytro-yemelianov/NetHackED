//! Multi-floor dungeon navigation, level caching, persistence, and branch transitions.

use std::collections::HashMap;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::ItemKindId;
use nethacked_i18n::{HeldByPet, Messages};
use nethacked_types::BranchId;

use crate::events::GameEvent;
use crate::priest::forget_temple_times;
use crate::world::{say, SimulationWorld, StoredLevel};

impl SimulationWorld {
    /// Pack the current floor into the StoredLevel cache: every non-player, non-steed actor,
    /// every floor item, items carried by packed monsters and everything transitively inside
    /// those containers (cycle-safe), plus their unpaid-ledger entries. Items the hero carries
    /// stay in the arena; stale quiver/wield references are cleared first. Her companions
    /// `mydogs` (C's `gm.mydogs`) go with her; a vault guard parked at <0,0> is on `fmon` still
    /// and is stored.
    pub(crate) fn pack_current_level(&mut self, mydogs: &[ActorId]) {
        self.migrants_leave();
        self.register_existing_artifacts();
        let from_key = (self.current_branch, self.depth);
        let steed_id = self.hero.mount.as_ref().map(|m| m.steed_id);

        // Quiver and wielded item must refer to something the hero carries.
        let carried = |w: &Self, id: ItemId| {
            w.arena
                .items
                .get(id)
                .is_some_and(|it| it.location == ItemLocation::CarriedBy(w.player_id))
        };
        if self.uquiver().is_some_and(|q| !carried(self, q)) {
            self.set_uquiver(None);
        }
        if self.uwep().is_some_and(|w| !carried(self, w)) {
            self.set_uwep(None);
        }

        let stays =
            |id: &ActorId| *id != self.player_id && Some(*id) != steed_id && !mydogs.contains(id);
        let monster_ids: Vec<ActorId> = self.arena.actors.keys().filter(stays).collect();

        let monster_set: std::collections::HashSet<ActorId> = monster_ids.iter().copied().collect();
        // the level's items: on the floor, carried by packed monsters, and all inside those
        let mut item_ids: Vec<ItemId> = self
            .arena
            .items
            .iter()
            .filter(|(_, it)| match it.location {
                ItemLocation::Floor(_) | ItemLocation::Buried(_) => true,
                ItemLocation::CarriedBy(a) => monster_set.contains(&a),
                _ => false,
            })
            .map(|(id, _)| id)
            .collect();
        let mut item_set: std::collections::HashSet<ItemId> = item_ids.iter().copied().collect();
        let mut i = 0;
        while i < item_ids.len() {
            for child in self.arena.items_in_container(item_ids[i]) {
                if item_set.insert(child) {
                    item_ids.push(child);
                }
            }
            i += 1;
        }

        let mut monsters = Vec::with_capacity(monster_ids.len());
        for mid in monster_ids {
            if let Some(mut actor) = self.arena.destroy_actor(mid) {
                forget_temple_times(&mut actor); // C savemonchn
                monsters.push((mid, actor));
            }
        }
        self.cache_object_timers(from_key.0, from_key.1, &item_ids);
        let gone = |iid: ItemId| Some((iid, self.arena.destroy_item(iid)?));
        let items = item_ids.into_iter().filter_map(gone).collect();

        let stored_current = StoredLevel {
            level: self.level.clone(),
            monsters,
            items,
            tmstamp: self.scheduler.turn,
        };

        self.store_worms(from_key); // C savelev's save_worm
        match self.stored_levels.iter().position(|(k, _)| *k == from_key) {
            Some(pos) => self.stored_levels[pos] = (from_key, stored_current),
            None => self.stored_levels.push((from_key, stored_current)),
        }
    }

    /// A mounted hero's steed arrives on the same square as the hero.
    pub(crate) fn place_steed_with_hero(&mut self) {
        let Some(steed_id) = self.hero.mount.as_ref().map(|m| m.steed_id) else {
            return;
        };
        let Some(hero_coord) = self.arena.actors.get(self.player_id).map(|p| p.coord) else {
            return;
        };
        if let Some(steed) = self.arena.actors.get_mut(steed_id) {
            steed.coord = hero_coord;
        } else {
            self.hero.mount = None;
        }
    }

    /// Puts a cached level back: its monsters and objects get new handles, and
    /// every reference and object timer follows them. A bill names its
    /// objects by C's `o_id`, which they keep.
    fn restore_stored_level(&mut self, branch: BranchId, depth: usize, stored: StoredLevel) {
        self.level = stored.level;
        self.rest_regions(self.scheduler.turn as i64 - stored.tmstamp as i64);

        let actor_map = self.restore_monsters(stored.monsters);
        let mut item_map = HashMap::new();
        let mut spawned = Vec::with_capacity(stored.items.len());
        // oldest first, so that each pile and pack keeps its order
        let mut stored_items = stored.items;
        stored_items.sort_by_key(|(_, it)| it.link);
        for (old, it) in stored_items {
            let new = self.arena.spawn_item(it);
            item_map.insert(old, new);
            spawned.push(new);
        }
        let fallback = ItemLocation::Floor(self.level.stairs_up);
        for new in spawned {
            if let Some(it) = self.arena.items.get_mut(new) {
                it.location = match it.location.clone() {
                    ItemLocation::InContainer(old) => item_map
                        .get(&old)
                        .map(|n| ItemLocation::InContainer(*n))
                        .unwrap_or(fallback.clone()),
                    ItemLocation::CarriedBy(old) => actor_map
                        .get(&old)
                        .map(|n| ItemLocation::CarriedBy(*n))
                        .unwrap_or(fallback.clone()),
                    other => other,
                };
            }
        }
        self.food_and_book_are_back(&item_map);
        self.restore_wielded_by_monsters(actor_map.values().copied());
        self.restore_object_timers(branch, depth, |old| item_map.get(&old).copied());
        self.catch_up_restored(actor_map.into_values());
    }

    /// The meal, the tin and the book she left on the level are hers to go on with: C finds
    /// them again by `victual.o_id`, `tin.o_id` and `spbook.o_id`.
    // C: part of restore.c restobjchn, save.c saveobjchn
    fn food_and_book_are_back(&mut self, item_map: &HashMap<ItemId, ItemId>) {
        let food = &mut self.moveloop;
        let left = [
            &mut food.victual.piece,
            &mut food.tin.tin,
            &mut self.spells.spbook.book,
        ];
        for obj in left {
            *obj = obj.map(|old| item_map.get(&old).copied().unwrap_or(old));
        }
    }

    /// Restore an existing cached level or make a new one.
    pub fn unpack_or_generate_level(&mut self, branch: BranchId, depth: usize) -> Vec<GameEvent> {
        let mut events = self.unpack_level(branch, depth);
        events.extend(self.level_settled());
        events
    }

    /// C do.c:1816-1823: after the monsters' arrival, the view and the
    /// object timers that went off while the hero was away.
    pub(crate) fn level_settled(&mut self) -> Vec<GameEvent> {
        self.vision_recalc();
        self.run_object_timers()
    }

    /// The level `branch`, `depth`, restored or made; the hero is not there yet.
    pub(crate) fn unpack_level(&mut self, branch: BranchId, depth: usize) -> Vec<GameEvent> {
        self.clear_level_structures();
        self.register_existing_artifacts();
        self.oinit(); // C (mklev.c:1264, do.c:1713): on every arrival, before the fill
        let mut events = Vec::new();
        let target_key = (branch, depth);
        self.restore_worms(target_key); // C getlev's rest_worm; a new level has none
        if let Some(pos) = self
            .stored_levels
            .iter()
            .position(|(k, _)| *k == target_key)
        {
            let (_, stored) = self.stored_levels.remove(pos);
            self.restore_stored_level(branch, depth, stored);
        } else {
            let from = (self.current_branch, self.depth);
            (self.current_branch, self.depth) = (branch, depth); // C u.uz
            self.mklev(&mut events); // sets C's gi.in_mklev, until run_object_timers
            (self.current_branch, self.depth) = from;
        }

        self.in_mklev = false;
        events
    }

    /// The command `>`: down the stairway under the hero.
    // C's jump through a trap door is never reached: `uescaped_shaft` has sent the hero to
    // `dotrap`
    // not modelled: `dodown`'s question at the gate to Gehennom and `gehennom_entered` (M7)
    // C: do.c dodown
    pub(crate) fn handle_descend(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if !self.arena.actors.contains_key(self.player_id) || self.dodown_checks(&mut events) {
            return events;
        }
        let here = self.hero_coord();
        let down = self.stairway_at(here).is_some_and(|s| !s.up);
        if !down {
            self.dodown_no_stairs(&mut events);
        } else if self.pet_holds_back(&mut events) {
        } else if !self.leader_refuses(&mut events) {
            self.next_level(true, &mut events);
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// `dodown` and `doup`: her leashed pet cannot come along; no time.
    // C: do.c dodown; do.c doup
    fn pet_holds_back(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let held = !self.next_to_u(events);
        if held {
            say(events, Messages::held_by_pet(HeldByPet::Held, self.locale));
        }
        held
    }

    /// The leader's word on the stairs down from the Quest's home, which C has her ask for:
    /// whether she is refused. The texts are those of C's `chat_with_leader`. A dead leader says
    /// nothing, and `ok_to_quest` lets her go.
    // not modelled: quest.c's `quest_chat` with the leader, who greets her first and sends the
    // refused back through the portal (M8)
    fn leader_refuses(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let unassigned = self.quest_state.progress == nethacked_core::QuestProgress::Unassigned;
        let asks = unassigned && !self.quest_state.killed_leader;
        if !asks || !self.at_level(self.dungeon.topology.qstart_level) {
            return false;
        }
        let hero = nethacked_core::HeroQuestEligibility {
            experience_level: self.hero_level(),
            alignment_record: self.alignment_record,
            is_hostile_to_leader: false,
        };
        let refused = nethacked_core::consult_leader(&mut self.quest_state, &hero).is_err();
        let msgid = match refused {
            true if hero.experience_level < nethacked_core::QUEST_MIN_LEVEL => "badlevel",
            true => "badalign",
            false => "assignquest",
        };
        self.qt_pager(msgid, events);
        refused
    }

    /// The hero who leaves the Quest's home with its artifact in her pack (C `u.uhave.questart`)
    /// has done her Quest, if her leader lives to take it.
    // not modelled: quest.c's `finish_quest` before the leader (M8)
    fn quest_done(&mut self, events: &mut Vec<GameEvent>) {
        let has = { self.invent().into_iter() }.any(|o| self.is_quest_artifact(o));
        let state = &mut self.quest_state;
        if !has || state.killed_leader || !nethacked_core::return_to_leader_with_artifact(state) {
            return;
        }
        let thanked = std::mem::replace(&mut self.quest_state.got_thanks, true);
        self.quest_state.qcompleted = true; // C finish_quest, with the artifact
        let text = if thanked { "offeredit2" } else { "offeredit" };
        self.qt_pager(text, events);
        if self
            .m_carrying(self.player_id, ItemKindId::BELL_OF_OPENING)
            .is_none()
        {
            self.com_pager("quest_complete_no_bell", events);
        }
    }

    /// The command `<` after `doup`'s question: up the stairway under the hero.
    // C: do.c doup
    pub(crate) fn handle_ascend(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let up = (self.stairway_at(self.hero_coord())).is_some_and(|s| s.up);
        if !up {
            say(&mut events, Messages::no_stairs_up(self.locale));
        } else if self.doup_too_heavy(&mut events) || self.pet_holds_back(&mut events) {
        } else {
            self.prev_level(true, &mut events);
            if self.ending.game.is_none() {
                self.scheduler.hero_act(NORMAL_SPEED);
            }
        }
        events
    }
}

mod arrive;
pub(crate) mod goto;
mod leave;
mod news;
pub(crate) use goto::Arrival;

#[cfg(all(test, feature = "oracle"))]
mod room_bonus_tests;
#[cfg(all(test, feature = "oracle"))]
mod room_item_tests;

#[cfg(all(test, feature = "oracle"))]
mod artifact_room_tests;

#[cfg(all(test, feature = "oracle"))]
mod artifact_cache_tests;

#[cfg(test)]
mod cache_slot_tests;

#[cfg(test)]
mod leave_tests;

#[cfg(test)]
mod walk_tests;

#[cfg(test)]
mod ways_tests;

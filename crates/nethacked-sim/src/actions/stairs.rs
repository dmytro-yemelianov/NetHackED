//! Multi-floor dungeon navigation, level caching, persistence, and branch transitions.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_types::{BranchCoord, BranchId, Coord, Tile, COLNO, ROWNO};
use rand::Rng;

use crate::events::GameEvent;
use crate::mkobj::Birthplace;
use crate::world::{SimulationWorld, StoredLevel};
#[cfg(test)]
use nethacked_data::{ItemKindId, MonsterSpeciesId};
#[cfg(test)]
use room_loot::Script;

pub const SANCTUM_DEPTH: usize = 6;

/// Without the completed invocation, the push can never land on Moloch's Sanctum.
pub fn clamp_mysterious_force(pushed: usize, sanctum_open: bool) -> usize {
    if sanctum_open {
        pushed
    } else {
        pushed.min(SANCTUM_DEPTH - 1)
    }
}

impl SimulationWorld {
    /// Same-level random teleport (C `safe_teleds`, `do.c:1566`): move the hero to a
    /// random passable, unoccupied tile. Approximation: uniform over valid tiles
    /// rather than C's retry-until-`goodpos` loop; no-op if no tile exists.
    pub(crate) fn teleport_hero_randomly(&mut self) {
        let mut spots = Vec::new();
        for y in 0..ROWNO {
            for x in 0..COLNO {
                if let Some(c) = Coord::new(x, y) {
                    if self.level.is_passable(c) && self.actor_at(c).is_none() {
                        spots.push(c);
                    }
                }
            }
        }
        if spots.is_empty() {
            return;
        }
        let pick = spots[self.rn2(spots.len() as u32) as usize];
        self.u_on_newpos(pick);
        self.place_steed_with_hero();
    }

    /// Pack the current floor into the StoredLevel cache: every non-player, non-steed actor,
    /// every floor item, items carried by packed monsters and everything transitively inside
    /// those containers (cycle-safe), plus their unpaid-ledger entries. Items the hero carries
    /// stay in the arena; stale quiver/wield references are cleared first.
    pub(crate) fn pack_current_level(&mut self) {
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

        // the hero's companions are off the map (column 0): C's `mydogs`
        let monster_ids: Vec<ActorId> = (self.arena.actors.iter())
            .filter(|(id, a)| *id != self.player_id && Some(*id) != steed_id && a.coord.x != 0)
            .map(|(id, _)| id)
            .collect();

        let monster_set: std::collections::HashSet<ActorId> = monster_ids.iter().copied().collect();
        // Items belonging to the level: floor items, items carried by packed monsters, and
        // everything transitively inside those.
        let mut item_ids: Vec<ItemId> = self
            .arena
            .items
            .iter()
            .filter(|(_, it)| match it.location {
                ItemLocation::Floor(_) => true,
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
            if let Some(actor) = self.arena.destroy_actor(mid) {
                monsters.push((mid, actor));
            }
        }
        let mut items = Vec::with_capacity(item_ids.len());
        self.cache_object_timers(from_key.0, from_key.1, &item_ids);
        for iid in &item_ids {
            if let Some(item) = self.arena.destroy_item(*iid) {
                items.push((*iid, item));
            }
        }

        let (level_unpaid, hero_unpaid): (Vec<_>, Vec<_>) = std::mem::take(&mut self.unpaid_items)
            .into_iter()
            .partition(|(iid, _)| item_set.contains(iid));
        self.unpaid_items = hero_unpaid;

        let stored_current = StoredLevel {
            level: self.level.clone(),
            monsters,
            items,
            unpaid_items: level_unpaid,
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
    /// every reference, bill and object timer follows them.
    fn restore_stored_level(&mut self, branch: BranchId, depth: usize, stored: StoredLevel) {
        self.level = stored.level;

        let actor_map = self.restore_monsters(stored.monsters);
        let mut item_map = std::collections::HashMap::new();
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
        self.restore_wielded_by_monsters(actor_map.values().copied());
        for (old, cost) in stored.unpaid_items {
            if let Some(new) = item_map.get(&old) {
                self.unpaid_items.push((*new, cost));
            }
        }
        // Only restored live handles move. Detached origins and creditor
        // identities remain immutable historical traces, in Vec order.
        for (id, _) in &mut self.billing.live_terms {
            if let Some(new) = item_map.get(id) {
                *id = *new;
            }
        }
        self.restore_object_timers(branch, depth, |old| item_map.get(&old).copied());
        self.catch_up_restored(actor_map.into_values());
    }

    /// Restore an existing cached level or procedurally generate a new level.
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
        self.oinit(); // C (mklev.c:1264, sp_lev.c:6007, do.c:1713): on every arrival, before the fill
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
            self.in_mklev = true; // C gi.in_mklev, until run_object_timers
            let from = (self.current_branch, self.depth);
            (self.current_branch, self.depth) = (branch, depth); // C u.uz
            let place = Birthplace {
                branch,
                depth,
                in_mklev: true,
            };
            self.generate_level(branch, depth, place, &mut events);
            (self.current_branch, self.depth) = from;
        }

        self.in_mklev = false;
        events
    }

    pub(crate) fn handle_descend(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };
        if self.dodown_checks(&mut events) {
            return events;
        }

        // Gehennom bottom floor: Vibrating Square subterranean portal
        if self.current_branch == BranchId::Gehennom
            && self.depth == 5
            && self.vibrating_square == Some(player.coord)
        {
            if nethacked_core::is_sanctum_accessible(self.ritual_progress) {
                self.goto_level(BranchId::Gehennom, 6, true, &mut events);
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::portal_moloch_sanctum(self.locale).into(),
                });
                self.scheduler.hero_act(NORMAL_SPEED);
                return events;
            } else {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::portal_sealed_need_ritual(self.locale).into(),
                });
                return events;
            }
        }

        let tile = self.level.get_tile(player.coord).clone();
        match tile {
            Tile::Stairs { up: false } => {
                if self.current_branch == BranchId::Quest && self.depth == 1 {
                    let p_lvl = player.level;
                    let hero_elig = nethacked_core::HeroQuestEligibility {
                        experience_level: p_lvl,
                        alignment_record: self.alignment_record,
                        is_hostile_to_leader: false,
                    };
                    let quest_cfg =
                        nethacked_core::get_role_quest_config_or_default(&self.role_name);
                    if self.quest_state.progress == nethacked_core::QuestProgress::Unassigned {
                        if nethacked_core::consult_leader(&mut self.quest_state, &hero_elig)
                            .is_err()
                        {
                            events.push(GameEvent::LogMessage {
                                text: nethacked_i18n::Messages::quest_leader_reject_level(
                                    quest_cfg.leader_name,
                                    nethacked_core::QUEST_MIN_LEVEL,
                                    self.locale,
                                ),
                            });
                            return events;
                        } else {
                            events.push(GameEvent::LogMessage {
                                text: nethacked_i18n::Messages::quest_leader_accept(
                                    quest_cfg.leader_name,
                                    quest_cfg.artifact_name,
                                    quest_cfg.nemesis_name,
                                    self.locale,
                                ),
                            });
                        }
                    }
                }

                self.goto_level(self.current_branch, self.depth + 1, true, &mut events);
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::descend_deeper(self.shown_level(), self.locale),
                });
                self.scheduler.hero_act(NORMAL_SPEED);
            }
            Tile::BranchStairs {
                branch,
                level,
                up: false,
            } => {
                self.goto_level(branch, level, true, &mut events);
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::enter_branch(
                        &format!("{branch:?}"),
                        level,
                        self.locale,
                    ),
                });
                self.scheduler.hero_act(NORMAL_SPEED);
            }
            _ => {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::no_stairs_down(self.locale).into(),
                });
            }
        }

        events
    }

    pub(crate) fn handle_ascend(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };

        let tile = self.level.get_tile(player.coord).clone();
        if self.doup_too_heavy(&tile, &mut events) {
            return events;
        }
        match tile {
            Tile::Stairs { up: true } => {
                if self.depth > 1 {
                    // Gehennom Mysterious Force when ascending with the real Amulet of Yendor
                    let has_amulet = self.invent().iter().any(|&iid| {
                        self.arena
                            .items
                            .get(iid)
                            .is_some_and(crate::actions::items::is_real_amulet)
                    });
                    if self.current_branch == BranchId::Gehennom && has_amulet {
                        let hero_align = player.alignment;
                        let t = self.rng.random::<u32>();
                        let a = self.rng.random::<u32>();
                        let b = self.rng.random::<u32>();
                        let c = self.rng.random::<u32>();
                        let outcome = nethacked_core::mysterious_force(
                            self.depth,
                            SANCTUM_DEPTH,
                            self.mysterious_force_count,
                            hero_align,
                            t,
                            a,
                            b,
                        );
                        if outcome != nethacked_core::MysteriousForceOutcome::NoEffect {
                            self.mysterious_force_count =
                                self.mysterious_force_count.saturating_add(
                                    nethacked_core::mysterious_force_counter_increment(
                                        self.depth, outcome, c,
                                    ),
                                );
                            events.push(GameEvent::LogMessage {
                                text: nethacked_i18n::Messages::mysterious_force_surrounds(
                                    self.locale,
                                )
                                .into(),
                            });
                        }
                        if outcome == nethacked_core::MysteriousForceOutcome::SameLevelTeleport {
                            self.teleport_hero_randomly();
                            self.scheduler.hero_act(NORMAL_SPEED);
                            return events;
                        }
                        let pushed = match outcome {
                            nethacked_core::MysteriousForceOutcome::PushDown(p) => {
                                Some(clamp_mysterious_force(
                                    p,
                                    nethacked_core::is_sanctum_accessible(self.ritual_progress),
                                ))
                            }
                            _ => None,
                        };
                        if let Some(pushed_depth) = pushed.filter(|&p| p != self.depth) {
                            self.goto_level(BranchId::Gehennom, pushed_depth, true, &mut events);
                            events.push(GameEvent::LogMessage {
                                text: nethacked_i18n::Messages::mysterious_force_pushes(
                                    pushed_depth,
                                    self.locale,
                                ),
                            });
                            self.scheduler.hero_act(NORMAL_SPEED);
                            return events;
                        }
                    }

                    self.goto_level(self.current_branch, self.depth - 1, false, &mut events);
                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::ascend_to_level(
                            self.shown_level(),
                            self.locale,
                        ),
                    });
                    self.scheduler.hero_act(NORMAL_SPEED);
                } else if self.current_branch == BranchId::DungeonsOfDoom {
                    // Surface check for Victory with Amulet of Yendor
                    let has_amulet = self.invent().iter().any(|&iid| {
                        self.arena
                            .items
                            .get(iid)
                            .is_some_and(crate::actions::items::is_real_amulet)
                    });
                    // C goes on to the Planes with the Amulet (M6 adds them);
                    // without it, `done(ESCAPED)`.
                    if has_amulet {
                        self.ascend(&mut events);
                        events.push(GameEvent::LogMessage {
                            text: nethacked_i18n::Messages::victory_ascend_amulet(self.locale)
                                .into(),
                        });
                    } else {
                        let escaped = crate::end::EndHow::Escaped;
                        events.extend(self.end_game(escaped, crate::end::Killer::default()));
                    }
                } else {
                    // Branch level 1 stairs up returning to parent branch
                    if let Some(parent) = nethacked_core::branch::exit_branch(BranchCoord {
                        branch: self.current_branch,
                        depth: self.depth,
                    }) {
                        self.goto_level(parent.branch, parent.depth, false, &mut events);
                        events.push(GameEvent::LogMessage {
                            text: nethacked_i18n::Messages::return_to_branch_level(
                                &format!("{:?}", parent.branch),
                                parent.depth,
                                self.locale,
                            ),
                        });
                        self.scheduler.hero_act(NORMAL_SPEED);
                    }
                }
            }
            Tile::BranchStairs {
                branch,
                level,
                up: true,
            } => {
                if self.current_branch == BranchId::Quest && self.depth == 1 {
                    let quest_cfg =
                        nethacked_core::get_role_quest_config_or_default(&self.role_name);
                    if self.quest_state.progress == nethacked_core::QuestProgress::NemesisDefeated
                        && self.quest_state.artifact_location
                            == nethacked_core::ArtifactLocation::CarriedByHero
                    {
                        nethacked_core::return_to_leader_with_artifact(&mut self.quest_state);
                        events.push(GameEvent::LogMessage {
                            text: nethacked_i18n::Messages::quest_completed(
                                quest_cfg.leader_name,
                                quest_cfg.artifact_name,
                                self.locale,
                            ),
                        });
                    }
                }

                self.goto_level(branch, level, false, &mut events);
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::return_to_branch_level(
                        &format!("{branch:?}"),
                        level,
                        self.locale,
                    ),
                });
                self.scheduler.hero_act(NORMAL_SPEED);
            }
            _ => {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::no_stairs_up(self.locale).into(),
                });
            }
        }

        events
    }
}

mod arrive;
mod generate;
mod goto;
mod room_loot;

#[cfg(all(test, feature = "oracle"))]
mod room_item_tests;

#[cfg(all(test, feature = "oracle"))]
mod fixed_object_tests;

#[cfg(all(test, feature = "oracle"))]
mod artifact_room_tests;

#[cfg(all(test, feature = "oracle"))]
mod artifact_cache_tests;

#[cfg(test)]
mod cache_slot_tests;

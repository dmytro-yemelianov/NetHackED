//! Multi-floor dungeon navigation, level caching, persistence, and branch transitions.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::{ItemKindId, MonsterSpeciesId};
use nethacked_dungeon::{
    generate_dungeon_level, generate_gehennom_maze_level, generate_moloch_sanctum_level,
    generate_sokoban_level, generate_valley_of_the_dead,
};
use nethacked_types::{BranchCoord, BranchId, Coord, Tile, COLNO, ROWNO};
use rand::Rng;

use crate::events::GameEvent;
use crate::mkobj::Birthplace;
use crate::mon_types::MmFlags;
use crate::world::{SimulationWorld, StoredLevel};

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

        let monster_ids: Vec<ActorId> = self
            .arena
            .actors
            .iter()
            .filter(|(id, _)| *id != self.player_id && Some(*id) != steed_id)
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

        if let Some(pos) = self.stored_levels.iter().position(|(k, _)| *k == from_key) {
            self.stored_levels[pos] = (from_key, stored_current);
        } else {
            self.stored_levels.push((from_key, stored_current));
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
    }

    /// Restore an existing cached level or procedurally generate a new level.
    pub fn unpack_or_generate_level(&mut self, branch: BranchId, depth: usize) -> Vec<GameEvent> {
        self.register_existing_artifacts();
        // C oinit() (mklev.c:1264, sp_lev.c:6007, do.c:1713): on every arrival, before the fill.
        self.oinit();
        let mut events = Vec::new();
        let target_key = (branch, depth);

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
            match (branch, depth) {
                (BranchId::Sokoban, _) => {
                    let (soko_level, boulder_coords) = generate_sokoban_level(depth);
                    self.level = soko_level;

                    // Spawn puzzle boulders (C: soko1-1.lua:40)
                    for bc in boulder_coords {
                        self.create_object(ItemKindId::BOULDER, bc, Script::default(), place);
                    }

                    // Prize chamber (at depth 1: Bag of Holding; C: soko1-1.lua:104)
                    let prize_coord = Coord::new_unchecked(64, 10);
                    let prize_kind = if depth == 1 {
                        ItemKindId::BAG_OF_HOLDING
                    } else {
                        ItemKindId::AMULET_OF_REFLECTION
                    };
                    self.create_object(prize_kind, prize_coord, Script::PRIZE, place);

                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::enter_sokoban(self.locale).into(),
                    });
                }
                (BranchId::GnomishMines, 3) => {
                    // Minetown! Complete with shops, temple, priest, and watchmen
                    let layout = nethacked_dungeon::generate_minetown_level(&mut self.rng);
                    self.level = layout.level;

                    self.create_priest(layout.priest_coord, &mut events);

                    for wc in layout.watchmen_coords {
                        self.create_species(MonsterSpeciesId::WATCHMAN, wc, &mut events);
                    }

                    for sc in layout.shopkeeper_coords {
                        self.create_shopkeeper(sc, &mut events);
                    }

                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::enter_minetown(self.locale).into(),
                    });
                }
                (BranchId::GnomishMines, 5) => {
                    // Mines' End! Sprawling labyrinth with guaranteed Luckstone
                    let (lvl, luckstone_coord) =
                        nethacked_dungeon::generate_mines_end_level(&mut self.rng);
                    self.level = lvl;

                    // C: minend-1.lua:77
                    let (stone, at) = (ItemKindId::LUCKSTONE, luckstone_coord);
                    self.create_object(stone, at, Script::PRIZE, place);

                    let by_turns = [MonsterSpeciesId::SILVER_DRAGON, MonsterSpeciesId::VAMPIRE];
                    self.inhabit_rooms(by_turns, &mut events);

                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::reach_mines_end(self.locale).into(),
                    });
                }
                (BranchId::GnomishMines, d) => {
                    // Caverns (1, 2, 4)
                    let lvl = nethacked_dungeon::generate_mines_cavern_level(&mut self.rng, d);
                    self.level = lvl;

                    let by_turns = [MonsterSpeciesId::GNOME, MonsterSpeciesId::DWARF];
                    self.inhabit_rooms(by_turns, &mut events);

                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::descend_gnomish_mines(self.locale).into(),
                    });
                }
                (BranchId::Gehennom, 1) => {
                    // Valley of the Dead
                    let lvl = generate_valley_of_the_dead(&mut self.rng);
                    self.level = lvl;

                    let by_turns = [MonsterSpeciesId::SKELETON, MonsterSpeciesId::VAMPIRE];
                    self.inhabit_rooms(by_turns, &mut events);

                    // Bell of Opening in Valley of the Dead (C: the nemesis
                    // has it, makemon.c:1379)
                    let bell_coord = self.level.rooms[1].center();
                    self.mongets_on_floor(ItemKindId::BELL_OF_OPENING, bell_coord, place);

                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::cross_valley_of_dead(self.locale).into(),
                    });
                }
                (BranchId::Gehennom, 5) => {
                    // Deepest Gehennom Maze with Vibrating Square
                    let (lvl, vs) = generate_gehennom_maze_level(&mut self.rng, 5, true);
                    self.level = lvl;
                    self.vibrating_square = vs;

                    self.inhabit_rooms([MonsterSpeciesId::SILVER_DRAGON; 2], &mut events);

                    // Invocation items on free floor reachable from the up stairs
                    let vs_avoid: Vec<Coord> = self.vibrating_square.into_iter().collect();
                    let rects: Vec<nethacked_dungeon::Rect> =
                        self.level.rooms.iter().map(|r| r.rect).collect();
                    let reach =
                        nethacked_dungeon::reachable_from(&self.level, self.level.stairs_up);
                    let mut order: Vec<Coord> =
                        nethacked_dungeon::find_free_floor(&self.level, &rects[1], &vs_avoid)
                            .into_iter()
                            .filter(|c| reach.contains(c))
                            .collect();
                    for (i, rect) in rects.iter().enumerate() {
                        if i == 1 {
                            continue;
                        }
                        for c in nethacked_dungeon::find_free_floor(&self.level, rect, &vs_avoid) {
                            if reach.contains(&c) && !order.contains(&c) {
                                order.push(c);
                            }
                        }
                    }
                    let mut spots = order.into_iter();
                    if let Some(c) = spots.next() {
                        // C: Vlad has it (makemon.c:1354)
                        self.mongets_on_floor(ItemKindId::CANDELABRUM_OF_INVOCATION, c, place);
                    }
                    if let Some(c) = spots.next() {
                        // C: wizard1.lua:60
                        let book = ItemKindId::SPE_BOOK_OF_THE_DEAD;
                        self.create_object(book, c, Script::default(), place);
                    }
                    for c in spots.take(7) {
                        // C: minetn-1.lua:99-102, where `quantity` is drawn
                        self.create_object(ItemKindId::WAX_CANDLE, c, Script::ONE, place);
                    }

                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::reach_bottom_gehennom(self.locale).into(),
                    });
                }
                (BranchId::Gehennom, SANCTUM_DEPTH) => {
                    // Moloch's Sanctum
                    let (lvl, _spawn) = generate_moloch_sanctum_level(&mut self.rng);
                    self.level = lvl;

                    // C `priestini` makes the high priest peaceful; `intemple` (priest.c:449-456)
                    // turns him hostile when the hero enters, with no alignment penalty
                    // (`set_malign`). No temple-entry hook: applied on arrival (divergence).
                    let priest = self.create_priest(self.level.stairs_down, &mut events);
                    // `set_malign` (priest.c:456) reads the shrine alignment
                    // `EPRI->shralign`, which is A_NONE here, not the species'.
                    if let Some(id) = priest {
                        self.arena.actors[id].is_peaceful = false;
                        self.set_malign_as(id, Some(nethacked_core::peace::A_NONE));
                    }

                    // C: the high priest has it (`priestini`)
                    let at = self.level.stairs_down;
                    self.mongets_on_floor(ItemKindId::AMULET_OF_YENDOR, at, place);

                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::enter_moloch_sanctum(self.locale).into(),
                    });
                    if priest.is_some() {
                        // priest.c:451-452, spoken with `verbalize1`.
                        events.push(GameEvent::LogMessage {
                            text: nethacked_i18n::Messages::sanctum_infidel(self.locale).into(),
                        });
                        events.push(GameEvent::LogMessage {
                            text: nethacked_i18n::Messages::sanctum_be_gone(self.locale).into(),
                        });
                    }
                }
                (BranchId::Gehennom, d) => {
                    // Intermediate Gehennom Mazes
                    let (lvl, _) = generate_gehennom_maze_level(&mut self.rng, d, false);
                    self.level = lvl;

                    let by_turns = [MonsterSpeciesId::SILVER_DRAGON, MonsterSpeciesId::VAMPIRE];
                    self.inhabit_rooms(by_turns, &mut events);

                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::delve_gehennom(d, self.locale),
                    });
                }
                (BranchId::Quest, 1) => {
                    let layout = nethacked_dungeon::generate_quest_home_level(
                        &mut self.rng,
                        &self.role_name,
                    );
                    self.level = layout.level;

                    let quest_cfg =
                        nethacked_core::get_role_quest_config_or_default(&self.role_name);
                    // Leader and guardians: M2_PEACEFUL, MS_LEADER / MS_GUARDIAN: peaceful.
                    // not modelled: STRAT_WAITFORU of the script, their things (M7)
                    let leader = self.species_named(quest_cfg.leader_name);
                    let at = layout.leader_coord;
                    if leader
                        .and_then(|m| self.create_monster(m, at, MmFlags::NONE, &mut events))
                        .is_none()
                    {
                        events.push(GameEvent::LogMessage {
                            text: format!(
                                "Quest leader '{}' missing from ruleset.",
                                quest_cfg.leader_name
                            ),
                        });
                    }

                    // C role.c `guardnum`: one guardian species per role.
                    if let Some(guardian) = self.species_named(quest_cfg.guardian_name) {
                        for gc in layout.guardian_coords {
                            self.create_monster(guardian, gc, MmFlags::NONE, &mut events);
                        }
                    }

                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::enter_quest_sanctuary(
                            quest_cfg.leader_name,
                            quest_cfg.home_desc,
                            self.locale,
                        ),
                    });
                }
                (BranchId::Quest, 2) => {
                    let lvl = nethacked_dungeon::generate_quest_locate_level(&mut self.rng, 2);
                    self.level = lvl;

                    let by_turns = [MonsterSpeciesId::GIANT_ANT, MonsterSpeciesId::SKELETON];
                    self.inhabit_rooms(by_turns, &mut events);

                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::labyrinth_quest_trial(self.locale).into(),
                    });
                }
                (BranchId::Quest, 3) => {
                    let layout = nethacked_dungeon::generate_quest_goal_level(
                        &mut self.rng,
                        &self.role_name,
                    );
                    self.level = layout.level;

                    let quest_cfg =
                        nethacked_core::get_role_quest_config_or_default(&self.role_name);
                    let nemesis = self.species_named(quest_cfg.nemesis_name);
                    let at = layout.nemesis_coord;
                    if let Some(id) =
                        nemesis.and_then(|m| self.create_monster(m, at, MmFlags::NONE, &mut events))
                    {
                        // The Tourist nemesis is the (M2_PEACEFUL) Master of Thieves;
                        // the quest goal level creates it with `peaceful = 0`
                        // (Tou-goal.lua:117). Every other nemesis is M2_HOSTILE.
                        // sp_lev.c:2127-2130: changing `mpeaceful` re-runs `set_malign`.
                        self.arena.actors[id].is_peaceful = false;
                        self.set_malign(id);
                    }

                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::arrive_quest_nemesis(
                            quest_cfg.goal_desc,
                            quest_cfg.nemesis_name,
                            self.locale,
                        ),
                    });
                }
                _ => {
                    let mut new_level = generate_dungeon_level(&mut self.rng);

                    // Place branch stairs in Dungeons of Doom
                    if branch == BranchId::DungeonsOfDoom && depth == 3 {
                        if let Some(room) = new_level.rooms.get(1) {
                            let branch_coord = Coord::new_unchecked(room.x1 + 1, room.y1 + 1);
                            new_level.set_tile(
                                branch_coord,
                                Tile::BranchStairs {
                                    branch: BranchId::GnomishMines,
                                    level: 1,
                                    up: false,
                                },
                            );
                        }
                    }
                    if branch == BranchId::DungeonsOfDoom && depth == 4 {
                        if let Some(room) = new_level.rooms.get(1) {
                            let branch_coord = Coord::new_unchecked(room.x1 + 1, room.y1 + 1);
                            new_level.set_tile(
                                branch_coord,
                                Tile::BranchStairs {
                                    branch: BranchId::Sokoban,
                                    level: 1,
                                    up: false,
                                },
                            );
                        }
                        if let Some(room) = new_level.rooms.get(2) {
                            let quest_coord = Coord::new_unchecked(room.x1 + 1, room.y1 + 1);
                            new_level.set_tile(
                                quest_coord,
                                Tile::BranchStairs {
                                    branch: BranchId::Quest,
                                    level: 1,
                                    up: false,
                                },
                            );
                        }
                    }
                    if branch == BranchId::DungeonsOfDoom && depth == 5 {
                        if let Some(room) = new_level.rooms.first() {
                            let branch_coord = Coord::new_unchecked(room.x1 + 1, room.y1 + 1);
                            new_level.set_tile(
                                branch_coord,
                                Tile::BranchStairs {
                                    branch: BranchId::Gehennom,
                                    level: 1,
                                    up: false,
                                },
                            );
                        }
                    }

                    self.level = new_level;

                    self.fill_rooms_with_monsters(&mut events);

                    // C mklev.c fill_ordinary_room: the rooms' random objects.
                    self.fill_rooms_with_objects(place);

                    // At depth 5 in Dungeons of Doom, spawn the Amulet of Yendor
                    if branch == BranchId::DungeonsOfDoom && depth == 5 {
                        if let Some(deepest_room) = self.level.rooms.last() {
                            let at = deepest_room.center();
                            self.mongets_on_floor(ItemKindId::AMULET_OF_YENDOR, at, place);
                            events.push(GameEvent::LogMessage {
                                text: nethacked_i18n::Messages::amulet_cosmic_radiance(self.locale)
                                    .into(),
                            });
                        }
                    }
                }
            }
            (self.current_branch, self.depth) = from;
        }

        // C do.c:1816-1823: catch up after delivery and reference restoration.
        self.in_mklev = false;
        self.vision_recalc();
        events.extend(self.run_object_timers());
        events
    }

    pub(crate) fn handle_descend(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };
        if self.dodown_levitation(&mut events) {
            return events;
        }

        // Gehennom bottom floor: Vibrating Square subterranean portal
        if self.current_branch == BranchId::Gehennom
            && self.depth == 5
            && self.vibrating_square == Some(player.coord)
        {
            if nethacked_core::is_sanctum_accessible(self.ritual_progress) {
                let from_depth = self.depth;
                self.pack_current_level();
                self.depth = 6;
                let gen_events = self.unpack_or_generate_level(BranchId::Gehennom, 6);
                events.extend(gen_events);

                self.arrive_at(self.level.stairs_up, &mut events);

                events.push(GameEvent::LevelChanged {
                    from_depth,
                    to_depth: self.depth,
                });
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

                let from_depth = self.depth;
                self.pack_current_level();
                self.depth += 1;
                let gen_events = self.unpack_or_generate_level(self.current_branch, self.depth);
                events.extend(gen_events);

                self.arrive_at(self.level.stairs_up, &mut events);

                events.push(GameEvent::LevelChanged {
                    from_depth,
                    to_depth: self.depth,
                });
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
                let from_depth = self.depth;
                self.pack_current_level();
                self.current_branch = branch;
                self.depth = level;
                let gen_events = self.unpack_or_generate_level(branch, level);
                events.extend(gen_events);

                self.arrive_at(self.level.stairs_up, &mut events);

                events.push(GameEvent::LevelChanged {
                    from_depth,
                    to_depth: self.depth,
                });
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
                            let from_depth = self.depth;
                            self.pack_current_level();
                            self.depth = pushed_depth;
                            let gen_events =
                                self.unpack_or_generate_level(BranchId::Gehennom, self.depth);
                            events.extend(gen_events);

                            self.arrive_at(self.level.stairs_up, &mut events);

                            events.push(GameEvent::LevelChanged {
                                from_depth,
                                to_depth: self.depth,
                            });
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

                    let from_depth = self.depth;
                    self.pack_current_level();
                    self.depth -= 1;
                    let gen_events = self.unpack_or_generate_level(self.current_branch, self.depth);
                    events.extend(gen_events);

                    self.arrive_at(self.level.stairs_down, &mut events);

                    events.push(GameEvent::LevelChanged {
                        from_depth,
                        to_depth: self.depth,
                    });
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
                        let from_depth = self.depth;
                        self.pack_current_level();
                        self.current_branch = parent.branch;
                        self.depth = parent.depth;
                        let gen_events = self.unpack_or_generate_level(parent.branch, parent.depth);
                        events.extend(gen_events);

                        self.arrive_at(self.level.stairs_down, &mut events);

                        events.push(GameEvent::LevelChanged {
                            from_depth,
                            to_depth: self.depth,
                        });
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

                let from_depth = self.depth;
                self.pack_current_level();
                self.current_branch = branch;
                self.depth = level;
                let gen_events = self.unpack_or_generate_level(branch, level);
                events.extend(gen_events);

                self.arrive_at(self.level.stairs_down, &mut events);

                events.push(GameEvent::LevelChanged {
                    from_depth,
                    to_depth: self.depth,
                });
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

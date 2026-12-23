//! The levels the engine makes, by dungeon and depth (the arms of
//! `unpack_or_generate_level`).

use nethacked_core::branch::branch_entrance_depth;
use nethacked_data::{ItemKindId, MonsterSpeciesId, RoleId};
use nethacked_dungeon::room::rtype::{OROOM, THEMEROOM};
use nethacked_dungeon::{
    generate_gehennom_maze_level, generate_moloch_sanctum_level, generate_sokoban_level,
    generate_valley_of_the_dead,
};
use nethacked_dungeon::{DungeonLevel, Room};
use nethacked_types::{BranchId, Coord, Tile};

use nethacked_dungeon::MINETOWN_TEMPLE;

use super::room_loot::Script;
use super::SANCTUM_DEPTH;
use crate::events::GameEvent;
use crate::mkobj::Birthplace;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// A new level `branch`, `depth`: its map, its monsters, its objects.
    pub(super) fn generate_level(
        &mut self,
        branch: BranchId,
        depth: usize,
        place: Birthplace,
        events: &mut Vec<GameEvent>,
    ) {
        match (branch, depth) {
            (BranchId::Sokoban, _) => self.gen_sokoban(depth, place, events),
            (BranchId::GnomishMines, 3) => self.gen_minetown(events),
            (BranchId::GnomishMines, 5) => self.gen_mines_end(place, events),
            (BranchId::GnomishMines, _) => self.gen_mines(depth, events),
            (BranchId::Gehennom, 1) => self.gen_valley(place, events),
            (BranchId::Gehennom, 5) => self.gen_gehennom_bottom(place, events),
            (BranchId::Gehennom, SANCTUM_DEPTH) => self.gen_sanctum(place, events),
            (BranchId::Gehennom, _) => self.gen_gehennom(depth, events),
            (BranchId::Quest, 1) => self.gen_quest_home(events),
            (BranchId::Quest, 2) => self.gen_quest_locate(events),
            (BranchId::Quest, 3) => self.gen_quest_goal(events),
            _ => self.gen_dungeon(branch, depth, place, events),
        }
        self.level.flags.hardfloor = self.has_hardfloor(branch, depth);
    }

    /// Whether the level's script in C's `dat/` has the flag `hardfloor`: the
    /// Valley, the sanctum, the quest's home (`*-strt.lua`) and its locate
    /// level (`*-loca.lua`, but not the Monk's and the Rogue's), Sokoban's
    /// entry (`soko4-*.lua`), the towers and the planes.
    // stands in for `des.level_flags` until M6b's levels
    fn has_hardfloor(&self, branch: BranchId, depth: usize) -> bool {
        match branch {
            BranchId::Gehennom => matches!(depth, 1 | SANCTUM_DEPTH),
            BranchId::Quest if depth == 2 => {
                !self.role_is(RoleId::Monk) && !self.role_is(RoleId::Rogue)
            }
            BranchId::Quest | BranchId::Sokoban => depth == 1,
            BranchId::VladsTower | BranchId::WizardsTower | BranchId::ElementalPlanes => true,
            _ => false,
        }
    }

    fn gen_sokoban(&mut self, depth: usize, place: Birthplace, events: &mut Vec<GameEvent>) {
        let (soko_level, boulder_coords) = generate_sokoban_level(depth);
        self.level = soko_level;
        self.level.flags.sokoban_rules = true; // `des.level_flags`

        // Spawn puzzle boulders (C: soko1-1.lua:40)
        for bc in boulder_coords {
            self.place_maker_object(ItemKindId::BOULDER, bc, Script::default(), place);
        }

        // Prize chamber (at depth 1: Bag of Holding; C: soko1-1.lua:104)
        let prize_coord = Coord::new_unchecked(64, 10);
        let prize_kind = if depth == 1 {
            ItemKindId::BAG_OF_HOLDING
        } else {
            ItemKindId::AMULET_OF_REFLECTION
        };
        self.place_maker_object(prize_kind, prize_coord, Script::PRIZE, place);

        events.push(GameEvent::LogMessage {
            text: nethacked_i18n::Messages::enter_sokoban(self.locale).into(),
        });
    }

    fn gen_minetown(&mut self, events: &mut Vec<GameEvent>) {
        // Minetown! Complete with shops, temple, priest, and watchmen
        let layout = nethacked_dungeon::generate_minetown_level(&mut self.rng);
        self.level = layout.level;

        // The town's temple and shops, which sp_lev.c makes with its rooms (create_altar,
        // fill_special_room)
        let (uz, shrine) = (self.u_uz(), layout.altar_coord);
        self.priestini(uz, MINETOWN_TEMPLE, shrine, false, events);

        for wc in layout.watchmen_coords {
            self.create_species(MonsterSpeciesId::WATCHMAN, wc, events);
        }

        for idx in 0..self.level.rooms.len() {
            self.fill_special_room(idx, events);
        }

        events.push(GameEvent::LogMessage {
            text: nethacked_i18n::Messages::enter_minetown(self.locale).into(),
        });
    }

    fn gen_mines_end(&mut self, place: Birthplace, events: &mut Vec<GameEvent>) {
        // Mines' End! Sprawling labyrinth with guaranteed Luckstone
        let (lvl, luckstone_coord) = nethacked_dungeon::generate_mines_end_level(&mut self.rng);
        self.level = lvl;

        // C: minend-1.lua:77
        let (stone, at) = (ItemKindId::LUCKSTONE, luckstone_coord);
        self.place_maker_object(stone, at, Script::PRIZE, place);

        let by_turns = [MonsterSpeciesId::SILVER_DRAGON, MonsterSpeciesId::VAMPIRE];
        self.inhabit_rooms(by_turns, events);

        events.push(GameEvent::LogMessage {
            text: nethacked_i18n::Messages::reach_mines_end(self.locale).into(),
        });
    }

    fn gen_mines(&mut self, depth: usize, events: &mut Vec<GameEvent>) {
        let d = depth;
        // Caverns (1, 2, 4)
        let lvl = nethacked_dungeon::generate_mines_cavern_level(&mut self.rng, d);
        self.level = lvl;

        let by_turns = [MonsterSpeciesId::GNOME, MonsterSpeciesId::DWARF];
        self.inhabit_rooms(by_turns, events);

        events.push(GameEvent::LogMessage {
            text: nethacked_i18n::Messages::descend_gnomish_mines(self.locale).into(),
        });
    }

    fn gen_valley(&mut self, place: Birthplace, events: &mut Vec<GameEvent>) {
        // Valley of the Dead
        let lvl = generate_valley_of_the_dead(&mut self.rng);
        self.level = lvl;

        let by_turns = [MonsterSpeciesId::SKELETON, MonsterSpeciesId::VAMPIRE];
        self.inhabit_rooms(by_turns, events);

        // Bell of Opening in Valley of the Dead (C: the nemesis
        // has it, makemon.c:1379)
        let bell_coord = self.level.rooms[1].center();
        self.mongets_on_floor(ItemKindId::BELL_OF_OPENING, bell_coord, place);

        events.push(GameEvent::LogMessage {
            text: nethacked_i18n::Messages::cross_valley_of_dead(self.locale).into(),
        });
    }

    fn gen_gehennom_bottom(&mut self, place: Birthplace, events: &mut Vec<GameEvent>) {
        // Deepest Gehennom Maze with Vibrating Square
        let (lvl, vs) = generate_gehennom_maze_level(&mut self.rng, 5, true);
        self.level = lvl;
        self.vibrating_square = vs;

        self.inhabit_rooms([MonsterSpeciesId::SILVER_DRAGON; 2], events);

        // Invocation items on free floor reachable from the up stairs
        let vs_avoid: Vec<Coord> = self.vibrating_square.into_iter().collect();
        let rects: Vec<nethacked_dungeon::Rect> = self.level.rooms.iter().map(|r| r.rect).collect();
        let reach = nethacked_dungeon::reachable_from(&self.level, self.level.stairs_up);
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
            self.place_maker_object(book, c, Script::default(), place);
        }
        for c in spots.take(7) {
            // C: minetn-1.lua:99-102, where `quantity` is drawn
            self.place_maker_object(ItemKindId::WAX_CANDLE, c, Script::ONE, place);
        }

        events.push(GameEvent::LogMessage {
            text: nethacked_i18n::Messages::reach_bottom_gehennom(self.locale).into(),
        });
    }

    fn gen_sanctum(&mut self, place: Birthplace, events: &mut Vec<GameEvent>) {
        // Moloch's Sanctum
        let (lvl, _spawn) = generate_moloch_sanctum_level(&mut self.rng);
        self.level = lvl;

        // C `priestini` makes the high priest peaceful; `intemple` (priest.c:449-456)
        // turns him hostile when the hero enters, with no alignment penalty
        // (`set_malign`). No temple-entry hook: applied on arrival (divergence).
        let priest = self.create_sanctum_priest(self.level.stairs_down, events);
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

    fn gen_gehennom(&mut self, depth: usize, events: &mut Vec<GameEvent>) {
        let d = depth;
        // Intermediate Gehennom Mazes
        let (lvl, _) = generate_gehennom_maze_level(&mut self.rng, d, false);
        self.level = lvl;

        let by_turns = [MonsterSpeciesId::SILVER_DRAGON, MonsterSpeciesId::VAMPIRE];
        self.inhabit_rooms(by_turns, events);

        events.push(GameEvent::LogMessage {
            text: nethacked_i18n::Messages::delve_gehennom(d, self.locale),
        });
    }

    fn gen_quest_home(&mut self, events: &mut Vec<GameEvent>) {
        let layout = nethacked_dungeon::generate_quest_home_level(&mut self.rng, &self.role_name);
        self.level = layout.level;

        let quest_cfg = nethacked_core::get_role_quest_config_or_default(&self.role_name);
        // Leader and guardians: M2_PEACEFUL, MS_LEADER / MS_GUARDIAN: peaceful.
        // not modelled: STRAT_WAITFORU of the script, their things (M7)
        let leader = self.species_named(quest_cfg.leader_name);
        let at = layout.leader_coord;
        if leader
            .and_then(|m| self.place_maker_monster(m, at, MmFlags::NONE, events))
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
                self.place_maker_monster(guardian, gc, MmFlags::NONE, events);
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

    fn gen_quest_locate(&mut self, events: &mut Vec<GameEvent>) {
        let lvl = nethacked_dungeon::generate_quest_locate_level(&mut self.rng, 2);
        self.level = lvl;

        let by_turns = [MonsterSpeciesId::GIANT_ANT, MonsterSpeciesId::SKELETON];
        self.inhabit_rooms(by_turns, events);

        events.push(GameEvent::LogMessage {
            text: nethacked_i18n::Messages::labyrinth_quest_trial(self.locale).into(),
        });
    }

    fn gen_quest_goal(&mut self, events: &mut Vec<GameEvent>) {
        let layout = nethacked_dungeon::generate_quest_goal_level(&mut self.rng, &self.role_name);
        self.level = layout.level;

        let quest_cfg = nethacked_core::get_role_quest_config_or_default(&self.role_name);
        let nemesis = self.species_named(quest_cfg.nemesis_name);
        let at = layout.nemesis_coord;
        if let Some(id) =
            nemesis.and_then(|m| self.place_maker_monster(m, at, MmFlags::NONE, events))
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

    /// An ordinary level (C `mklev`), with the engine's stairs into the Quest
    /// and the Amulet at the bottom.
    // C: do.c goto_level (mklev.c mklev)
    fn gen_dungeon(
        &mut self,
        branch: BranchId,
        depth: usize,
        place: Birthplace,
        events: &mut Vec<GameEvent>,
    ) {
        self.mklev(events);
        if branch == BranchId::DungeonsOfDoom && depth == branch_entrance_depth(BranchId::Quest) {
            place_quest_stairs(&mut self.level);
        }

        // At depth 5 in Dungeons of Doom, spawn the Amulet of Yendor
        if branch == BranchId::DungeonsOfDoom && depth == 5 {
            // not modelled: the Amulet with Moloch's high priest only (M6c); it lies in no shop,
            // temple or vault
            let ordinary = |r: &&Room| matches!(r.rtype, OROOM | THEMEROOM);
            let rooms = &self.level.rooms;
            if let Some(room) = rooms.iter().rfind(ordinary).or(rooms.last()) {
                let at = room.center();
                self.mongets_on_floor(ItemKindId::AMULET_OF_YENDOR, at, place);
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::amulet_cosmic_radiance(self.locale).into(),
                });
            }
        }
    }
}

/// The engine's stairs down into the Quest: the first floor square of the third room, or of
/// the first after it, that holds nothing.
// not modelled: the Quest's portal (C place_branch, mkportal), on a level C draws (M6b)
fn place_quest_stairs(level: &mut DungeonLevel) {
    let n = level.rooms.len();
    let floor = (0..n).map(|i| level.rooms[(i + 2) % n]).find_map(|room| {
        let squares = (room.y1 + 1..room.y2)
            .flat_map(|y| (room.x1 + 1..room.x2).map(move |x| Coord::new_unchecked(x, y)));
        squares
            .into_iter()
            .find(|c| *level.get_tile(*c) == Tile::Room && !level.traps.contains_key(c))
    });
    if let Some(at) = floor {
        let quest = Tile::BranchStairs {
            branch: BranchId::Quest,
            level: 1,
            up: false,
        };
        level.set_tile(at, quest);
    }
}

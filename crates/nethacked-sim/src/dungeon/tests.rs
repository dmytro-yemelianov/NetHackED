use nethacked_arena::{DLevel, ItemLocation, ItemRecord, MApType};
use nethacked_data::generation::DungeonAlign;
use nethacked_data::level_files::LEVEL_FILES;
<<<<<<< HEAD
use nethacked_data::roles::ROLES; // static-ok: test
use nethacked_data::{ItemKindId as K, RaceId};
use nethacked_dungeon::{DestArea, Rect};
||||||| 2cc8f099
use nethacked_data::roles::ROLES;
use nethacked_data::{ItemKindId as K, RaceId};
use nethacked_dungeon::{DestArea, Rect};
=======
use nethacked_data::roles::ROLES;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, RaceId};
use nethacked_dungeon::{DestArea, Rect, Room, RoomType};
>>>>>>> lane/sim
use nethacked_types::{BranchId, Buc, Coord, Tile};

use super::{branch_level, d_level, Branch, Dungeon, DungeonDef};
use crate::actions::stairs::Arrival;
use crate::events::GameEvent;
use crate::mkobj::Birthplace;
use crate::mon_types::MmFlags;
use crate::oracle::Draw;
use crate::world::SimulationWorld;

fn lev(dnum: i16, dlevel: i16) -> DLevel {
    DLevel { dnum, dlevel }
}

/// A main dungeon of five levels and a tower of three that climbs from its third.
fn tower() -> Dungeon {
    let def = |depth_start, entry_lev, num_dunlevs| DungeonDef {
        depth_start,
        entry_lev,
        num_dunlevs,
        ..DungeonDef::default()
    };
    Dungeon {
        dungeons: vec![def(1, 1, 5), def(1, 3, 3)],
        branches: vec![Branch {
            end1: lev(0, 3),
            end2: lev(1, 3),
            end1_up: true,
            ..Branch::default()
        }],
        ..Dungeon::default()
    }
}

#[test]
fn queries_read_a_made_dungeon() {
    let mut sim = SimulationWorld::new_with_seed(1);
    assert_eq!(sim.depth(lev(0, 3)), 3);
    assert!(!sim.dungeon.is_made());
    sim.dungeon = tower();
    // C dungeon.c depth, builds_up, Is_branchlev
    assert_eq!(sim.depth(lev(1, 1)), 1);
    assert!(sim.builds_up(lev(1, 2)) && !sim.builds_up(lev(0, 2)));
    assert!(sim.dungeon.branch_at(lev(1, 3)).is_some());
    // get_level: a depth above this dungeon is looked for in its parent
    sim.dungeon.dungeons[1].depth_start = 3;
    assert_eq!(sim.dungeon.get_level(lev(1, 2), 2), lev(0, 2));
    assert_eq!(sim.dungeon.get_level(lev(1, 2), 9), lev(1, 3));
}

/// The dungeon of seed `seed`, with the hero on the level called `at`.
fn made(seed: u64, at: &str) -> SimulationWorld {
    let mut sim = SimulationWorld::new_with_seed(seed);
    sim.init_dungeons();
    let to = sim.find_level(at).expect("a level of dungeon.lua").dlevel;
    put(&mut sim, to);
    sim
}

fn put(sim: &mut SimulationWorld, to: DLevel) {
    (sim.current_branch, sim.depth) = branch_level(to);
}

// C: dungeon.c ledger_no, ledger_to_dnum, ledger_to_dlev, maxledgerno
#[test]
fn every_level_has_its_own_ledger_number() {
    let sim = made(1, "oracle");
    let mut ledger = 0;
    for (dnum, dungeon) in sim.dungeon.dungeons.iter().enumerate() {
        for dlevel in 1..=dungeon.num_dunlevs {
            ledger += 1;
            let lev = lev(dnum as i16, dlevel);
            assert_eq!(sim.ledger_no(lev), i32::from(ledger));
            assert_eq!(sim.ledger_to_dnum(ledger), lev.dnum);
            assert_eq!(sim.ledger_to_dlev(ledger), lev.dlevel);
        }
    }
    assert_eq!(sim.maxledgerno(), ledger);
}

// C: dungeon.c find_level, find_branch, dungeon_branch, at_dgn_entrance, In_mines, In_quest,
// In_V_tower, single_level_branch
#[test]
fn a_made_dungeon_is_asked_by_name() {
    let mut sim = made(2, "OrAcLe");
    assert!(sim.find_level("nowhere").is_none());
    let mines = *sim.dungeon_branch("The Gnomish Mines").unwrap();
    let ends = Some((sim.ledger_no(mines.end1), sim.ledger_no(mines.end2)));
    // "The " may be left out
    assert_eq!(sim.dungeon.find_branch("gnomish mines"), ends);
    assert_eq!(sim.dungeon.find_branch("the gnomish mines"), ends);
    assert_eq!(sim.dungeon.find_branch("the mines"), None);
    let quest = *sim.dungeon_branch("The Quest").unwrap();
    assert!(!sim.at_dgn_entrance("The Quest"));
    put(&mut sim, quest.end1);
    assert!(sim.at_dgn_entrance("The Quest") && !sim.In_quest(sim.u_uz()));
    assert!(sim.In_quest(quest.end2) && sim.In_mines(mines.end2));
    let top = sim.dungeon.topology;
    assert!(sim.In_V_tower(lev(top.tower_dnum, 2)));
    assert!(sim.single_level_branch(top.knox_level) && !sim.single_level_branch(quest.end2));
}

// C: dungeon.c fixup_level_locations: gu.urole.filecode, the first letters of every role
#[test]
fn the_quest_files_of_every_role_are_in_the_pack() {
    let roles = ROLES; // static-ok: test
    for role in roles {
        let mut sim = SimulationWorld::new_with_seed(3);
        sim.role_name = role.name.to_string();
        sim.init_dungeons();
        let home = sim.Is_special(sim.dungeon.topology.qstart_level).unwrap();
        let file = format!("{}.lua", home.proto);
        let known = LEVEL_FILES.iter().any(|(name, _)| *name == file);
        assert!(known, "{}: {file}", role.name);
    }
}

// The ways out at the edges: C dungeon.c Can_fall_thru, Can_rise_up, find_hell, trap.c
// dng_bottom, dokick.c drop_to.
#[test]
fn the_edges_of_the_dungeon() {
    let mut sim = made(4, "minend");
    let here = Coord::new_unchecked(10, 10);
    assert!(sim.is_botlevel() && !sim.can_fall_thru());
    assert_eq!(sim.drop_to(0, here), None);
    // Sokoban is climbed from its last level to its first
    let soko = sim.dungeon.topology.sokoban_dnum;
    put(&mut sim, lev(soko, 1));
    assert!(sim.builds_up(sim.u_uz()) && !sim.can_rise_up_made());
    assert_eq!(sim.level_below(), 2);
    assert_eq!(sim.dng_bottom(BranchId::Sokoban), 4);
    // the Castle has a hard bottom with holes to the Valley
    let castle = sim.dungeon.topology.stronghold_level;
    put(&mut sim, castle);
    assert!(sim.is_botlevel() && sim.can_fall_thru() && !sim.can_dig_down());
    let valley = sim.dungeon.topology.valley_level;
    assert_eq!(sim.drop_to(0, here), Some(branch_level(valley)));
    let mut hell = DLevel::default();
    sim.find_hell(&mut hell);
    assert_eq!(hell, valley);
    assert_eq!(sim.depth(valley), sim.depth(castle) + 1);
    // no hole leads to the sanctum before the invocation
    let bottom = sim.dunlevs_in_dungeon(BranchId::Gehennom);
    assert_eq!(sim.dng_bottom(BranchId::Gehennom), bottom - 1);
}

// C: dungeon.c assign_rnd_level
#[test]
fn a_level_by_chance_stays_in_its_dungeon() {
    let mut sim = made(5, "oracle");
    let (mut dest, last) = (DLevel::default(), sim.dungeon.dungeons[2].num_dunlevs);
    for _ in 0..50 {
        sim.assign_rnd_level(&mut dest, lev(2, last - 1), 3);
        assert_eq!(dest, lev(2, last));
        sim.assign_rnd_level(&mut dest, lev(2, 2), -3);
        assert_eq!(dest, lev(2, 1));
        sim.assign_rnd_level(&mut dest, lev(2, 2), 2);
        assert!((3..=4).contains(&dest.dlevel));
    }
}

// C: dungeon.c induced_align, makemon.c align_shift. The Oracle's level is neutral by itself; the
// "lawful" of the Mines is lost: init_dungeon_dungeons puts D_ALIGN_LAWFUL (0x40) in three bits.
#[test]
fn an_altar_and_the_monsters_take_after_the_level() {
    let mut sim = made(6, "oracle");
    let mut copy = sim.clone();
    let place = |sim: &SimulationWorld| Birthplace {
        branch: sim.current_branch,
        depth: sim.depth,
        in_mklev: true,
    };
    assert_eq!(sim.induced_align(100), 2);
    copy.rn2(100);
    assert_eq!(sim.rng, copy.rng);
    assert_eq!(
        sim.monster_context(place(&sim)).align,
        DungeonAlign::Neutral
    );
    let mines = sim_level(&sim, "minend");
    put(&mut sim, mines);
    let align = sim.induced_align(100);
    assert_eq!((align, sim.rng.clone()), (1 << copy.rn2(3), copy.rng));
    assert_eq!(sim.monster_context(place(&sim)).align, DungeonAlign::None);
}

// C: dungeon.c In_W_tower, On_W_tower_level, Can_rise_up; mon.c mm_2way_aggression
#[test]
fn the_tower_of_the_wizard_has_an_inside() {
    let mut sim = made(7, "wizard1");
    let rect = |x1, y1, x2, y2| Rect { x1, y1, x2, y2 };
    sim.level.dndest = Some(DestArea {
        area: rect(1, 0, 79, 20),
        exclude: Some(rect(20, 5, 40, 15)),
    });
    let at = |x, y| Coord::new_unchecked(x, y);
    assert!(sim.in_w_tower_at(at(20, 15)) && !sim.in_w_tower_at(at(41, 15)));
    let hero = sim.player_id;
    sim.arena.actors[hero].coord = at(30, 10);
    assert!(!sim.can_rise_up_made());
    sim.arena.actors[hero].coord = at(50, 10);
    assert!(sim.can_rise_up_made());
    let medusa = sim_level(&sim, "medusa");
    put(&mut sim, medusa);
    assert!(!sim.in_w_tower_at(at(30, 10)));
}

fn sim_level(sim: &SimulationWorld, s: &str) -> DLevel {
    sim.find_level(s).unwrap().dlevel
}

// C: mklev.c mk_knox_portal
#[test]
fn the_portal_of_fort_ludios_is_made_once() {
    let mut sim = made(8, "oracle");
    let n = sim.dungeon.branches.len();
    let free = (11..sim_level(&sim, "medusa").dlevel)
        .map(|l| lev(0, l))
        .find(|&l| sim.dungeon.branch_at(l).is_none())
        .unwrap();
    let ends = |sim: &SimulationWorld| *sim.dungeon_branch("Fort Ludios").unwrap();
    let at = Coord::new_unchecked(10, 10);
    put(&mut sim, lev(0, 9)); // too near the surface
    (0..20).for_each(|_| sim.mk_knox_portal(at));
    assert_eq!(ends(&sim).end1.dnum as usize, sim.dungeon.dungeons.len());
    put(&mut sim, free);
    (0..40).for_each(|_| sim.mk_knox_portal(at));
    assert_eq!((ends(&sim).end1, sim.dungeon.branches.len()), (free, n));
    let copy = sim.rng.clone();
    put(&mut sim, lev(0, free.dlevel - 1));
    sim.mk_knox_portal(at);
    assert_eq!((ends(&sim).end1, sim.rng), (free, copy));
}

// C: dungeon.c earth_sense
#[test]
fn a_dwarf_senses_what_is_buried() {
    let at = Coord::new_unchecked(10, 10);
    for (race, tile, senses) in [
        (RaceId::Dwarf, Tile::Room, true),
        (RaceId::Dwarf, Tile::Corr, true),
        (RaceId::Dwarf, Tile::Ice { was_moat: false }, false),
        (RaceId::Human, Tile::Room, false),
    ] {
        let mut sim = SimulationWorld::new_with_seed(9);
        sim.hero_race = race;
        sim.level.set_tile(at, tile.clone());
        let hero = sim.player_id;
        sim.arena.actors[hero].coord = at;
        let rules = sim.ruleset.clone();
        let item: Option<ItemRecord> =
            rules.create_item_record_by_id(K::DAGGER, ItemLocation::Buried(at), Buc::Uncursed);
        sim.arena.spawn_item(item.unwrap());
        let mut events = Vec::new();
        sim.earth_sense(&mut events);
        assert_eq!(events.len(), usize::from(senses), "{race:?} {tile:?}");
    }
}

// C: teleport.c random_teleport_level; the depths of a made dungeon
#[test]
fn a_random_level_is_no_deeper_than_the_dungeon() {
    let mut sim = made(10, "minend");
    let (first, last) = sim.depth_range(BranchId::GnomishMines);
    assert_eq!(
        (
            sim.cur_depth(),
            sim.depth(d_level((BranchId::GnomishMines, 1)))
        ),
        (last, first)
    );
    for _ in 0..100 {
        assert!((1..=last).contains(&sim.random_teleport_level()));
    }
}

/// The hero of a made dungeon in the Valley, whose constant depth is 6, goes to `level` of
/// Gehennom: what she is told, and what a fall costs her.
fn goes_down(level: usize, how: Arrival) -> (Vec<String>, u32) {
    let mut sim = made(12, "valley");
    let hero = sim.player_id;
    (sim.arena.actors[hero].hp, sim.arena.actors[hero].max_hp) = (500, 500);
    let mut events = Vec::new();
    sim.goto_level_by(BranchId::Gehennom, level, how, &mut events);
    assert_eq!((sim.current_branch, sim.depth), (BranchId::Gehennom, level));
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    let said = events.iter().filter_map(line).collect();
    (said, 500 - sim.arena.actors[hero].hp)
}

// C: do.c goto_level, `up` and `dist`: depth(newlevel) against depth(&u.uz)
#[test]
fn the_way_down_goes_down_in_a_made_dungeon() {
    let by_stairs = Arrival {
        at_stairs: true,
        ..Arrival::default()
    };
    let (lines, _) = goes_down(2, by_stairs);
    assert!(!lines.iter().any(|l| l.contains(" up ")), "{lines:?}");
    let falling = Arrival {
        falling: true,
        ..Arrival::default()
    };
    let (_, hurt) = goes_down(9, falling);
    assert!((8..=48).contains(&hurt), "d(8, 6), not d(1, 6): {hurt}");
}

// C: mkobj.c mkgold, rnd(30 / max(12 - depth(&u.uz), 2)); makemon.c set_mimic_sym,
// rn2(10) >= depth(&u.uz)
#[test]
fn gold_and_shop_mimics_read_the_depth_of_a_made_dungeon() {
    let mut sim = made(13, "valley");
    let at = Coord::new_unchecked(10, 10);
    sim.mkgold(5, at); // a pile to add to, which draws nothing more
    let difficulty = sim.hero_level_difficulty();
    let draw = |arg, result| Draw {
        func: "rnd".into(),
        args: vec![arg],
        result,
        site: "test mkobj.c:0".into(),
    };
    sim.attach_tape(vec![draw(15, 15), draw(i64::from(difficulty) + 2, 1)]);
    let gold = sim.mkgold(0, at);
    assert_eq!((sim.arena.items[gold].quantity, sim.tape_left()), (21, 0));

    let mut sim = made(13, "valley");
    let around = Rect {
        x1: 5,
        y1: 5,
        x2: 15,
        y2: 15,
    };
    sim.level.set_rooms(vec![Room::new(around, RoomType::Shop)]);
    sim.level.set_tile(at, Tile::Room);
    let all = sim.ruleset.monsters.iter();
    let giant = all.clone().position(|d| d.id == Some(M::GIANT_MIMIC));
    let strange = (0..400).filter(|_| {
        let mon = sim.makemon(giant, Some(at), MmFlags::NONE, &mut Vec::new());
        let mon = sim.arena.actors.remove(mon.unwrap()).unwrap().mon;
        (mon.m_ap_type, mon.mappearance) == (MApType::Object, 0)
    });
    // two in fifteen; at a depth of 6 four in ten more
    let strange = strange.count();
    assert!((20..100).contains(&strange), "{strange}");
}

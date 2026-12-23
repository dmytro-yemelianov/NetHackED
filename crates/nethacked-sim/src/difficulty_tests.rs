//! `level_difficulty` in every branch, and that object and monster creation
//! read it.

use super::*;
use crate::mkobj::Birthplace;
use crate::mon_types::MmFlags;
use crate::oracle::Draw;
use crate::{EndHow, Killer};
use nethacked_arena::ItemLocation;
use nethacked_core::level_depth;
use nethacked_data::ItemKindId as K;
use nethacked_types::Coord;

fn world() -> SimulationWorld {
    SimulationWorld::new_with_seed(1)
}

fn tape(draws: &[(&str, i64, i64)]) -> Vec<Draw> {
    let draw = |&(func, arg, result): &(&str, i64, i64)| Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: "test mkobj.c:0".into(),
    };
    draws.iter().map(draw).collect()
}

/// The first level of the Mines, as it is made.
const MINES: Birthplace = Birthplace {
    branch: BranchId::GnomishMines,
    depth: 1,
    in_mklev: true,
};

fn give_the_amulet(w: &mut SimulationWorld) {
    let id = w.mksobj(K::AMULET_OF_YENDOR, false, false);
    w.arena.items[id].location = ItemLocation::CarriedBy(w.player_id);
    assert!(w.hero_has_amulet());
}

// C: dungeon.c:1431 depth, :991 depth_start; :2042 a branch that builds up
// (its own example: an entrance on 9, and the first level of Sokoban is 10)
#[test]
fn difficulty_is_the_way_the_hero_went() {
    use BranchId::*;
    let w = world();
    for (branch, level, difficulty) in [
        (DungeonsOfDoom, 1, 1),
        (DungeonsOfDoom, 5, 5),
        (GnomishMines, 1, 4),
        (GnomishMines, 5, 8),
        (Sokoban, 1, 5),
        (Sokoban, 3, 7),
        (Quest, 1, 4),
        (Quest, 3, 6),
        (Gehennom, 1, 6),
        (Gehennom, SANCTUM_DEPTH, 11),
    ] {
        let here = w.level_difficulty(branch, level);
        assert_eq!(here, difficulty, "{branch:?} {level}");
    }
}

// C: dungeon.c:2031-2034
#[test]
fn the_amulet_and_the_endgame_count_the_deepest_level() {
    let mut w = world();
    w.pack_current_level(); // Dungeons 1
    (w.current_branch, w.depth) = (BranchId::Gehennom, 2);
    w.pack_current_level();
    assert_eq!(w.level_difficulty(BranchId::DungeonsOfDoom, 3), 3);
    give_the_amulet(&mut w);
    assert_eq!(w.level_difficulty(BranchId::DungeonsOfDoom, 3), 7);
    assert_eq!(w.level_difficulty(BranchId::Gehennom, 4), 9, "here too");
    let player = w.player_id;
    for (level, difficulty) in [(1, 11), (10, 16)] {
        w.arena.actors[player].level = level;
        assert_eq!(w.level_difficulty(BranchId::ElementalPlanes, 1), difficulty);
    }
}

// C: dungeon.c deepest_lev_reached; finding F68
#[test]
fn the_deepest_level_is_a_depth_not_a_number_in_the_branch() {
    let mut w = world();
    w.pack_current_level(); // Dungeons 1
    (w.current_branch, w.depth) = (BranchId::GnomishMines, 3);
    assert_eq!(w.deepest_level(), level_depth(BranchId::GnomishMines, 3));
    assert!(w.deepest_level() > 3);
    w.pack_current_level();
    (w.current_branch, w.depth) = (BranchId::DungeonsOfDoom, 2);
    assert_eq!(w.deepest_level(), level_depth(BranchId::GnomishMines, 3));
}

// C: dungeon.c deepest_lev_reached (noquest), topten.c:684
#[test]
fn the_quest_is_deep_for_the_score_but_not_for_the_record() {
    let mut w = world();
    (w.current_branch, w.depth) = (BranchId::DungeonsOfDoom, 4);
    w.pack_current_level();
    (w.current_branch, w.depth) = (BranchId::Quest, 3);
    let quest = level_depth(BranchId::Quest, 3);
    assert!(quest > 4);
    assert_eq!(w.deepest_level(), quest);
    w.end_game(EndHow::Died, Killer::an("newt"));
    let end = w.game_end().unwrap();
    assert_eq!((end.deepest, end.maxlvl), (quest, 4));
}

// C: dungeon.c:2081; youprop.h:213 (the ring, not the intrinsic)
#[test]
fn a_ring_of_aggravate_monster_doubles_it() {
    let mut w = world();
    w.hero_props.get_mut(Prop::AggravateMonster).intrinsic = 1;
    assert_eq!(w.level_difficulty(BranchId::GnomishMines, 1), 4);
    w.hero_props.get_mut(Prop::AggravateMonster).extrinsic = 1;
    assert_eq!(w.level_difficulty(BranchId::GnomishMines, 1), 8);
    let player = w.player_id;
    w.arena.actors[player].level = 28;
    assert_eq!(w.level_difficulty(BranchId::ElementalPlanes, 1), 50); // 11 + 14
    w.arena.actors[player].level = 30;
    assert_eq!(w.level_difficulty(BranchId::ElementalPlanes, 1), 50);
}

// C: mkobj.c:362 mkbox_cnts `rnd(level_difficulty() + 2) * rnd(75)`
#[test]
fn a_box_in_the_mines_has_the_gold_of_its_depth() {
    let mut w = world();
    w.attach_tape(tape(&[
        ("rnd", 2, 1),
        ("rn2", 5, 1),  // locked,
        ("rn2", 10, 1), // not trapped,
        ("rn2", 8, 1),  // one object:
        ("rnd", 100, 82),
        ("rnd", 1000, 1),
        ("rnd", 2, 1),
        ("rnd", 6, 6),
        ("rnd", 75, 75),
    ]));
    let chest = w.mksobj_in(K::CHEST, true, false, MINES);
    assert_eq!(w.tape_left(), 0);
    let gold = w.arena.items_in_container(chest)[0];
    assert_eq!(w.arena.items[gold].quantity, 450);
}

// C: mkobj.c:1155 mksobj_init `rn2(level_difficulty() / 2 + 10) > 10`
#[test]
fn a_statue_in_the_mines_may_hold_a_book() {
    let mut w = world();
    let mut rules = (*w.ruleset).clone();
    let jackal = Some(nethacked_data::MonsterSpeciesId::JACKAL);
    for def in &mut rules.monsters {
        // the Mines' lawful alignment adds 2 to the jackal's chance of 1
        (def.frequency, def.maligntyp) = (u32::from(def.id == jackal), 0);
        if def.id != jackal {
            def.gen_flags.push("nogen".into());
        }
    }
    w.ruleset = std::sync::Arc::new(rules);
    w.attach_tape(tape(&[
        ("rnd", 2, 1),
        ("rn2", 3, 0),  // a jackal
        ("rn2", 12, 0), // empty; on the first level no statue holds a book
        ("rn2", 2, 0),
    ]));
    w.mksobj_in(K::STATUE, true, false, MINES);
    assert_eq!(w.tape_left(), 0);
}

// C: mkobj.c:2008-2010 mkgold: depth() in the multiplier, then
// level_difficulty(). In Sokoban they differ: 3 below the surface, but 5
#[test]
fn gold_reads_the_depth_and_the_difficulty() {
    let mut w = world();
    (w.current_branch, w.depth) = (BranchId::Sokoban, 1);
    w.attach_tape(tape(&[("rnd", 3, 2), ("rnd", 7, 7), ("rnd", 2, 1)]));
    let gold = w.mkgold(0, Coord::new_unchecked(3, 4));
    assert_eq!(w.tape_left(), 0);
    assert_eq!(w.arena.items[gold].quantity, 15);
}

// C: makemon.c:1669 rndmonst_adj (zlevel), through both of the engine's
// paths: an object's species and a random monster. A hero of level 1 on
// Gehennom's fifth level meets difficulties up to (10 + 1) / 2 = 5.
#[test]
fn species_follow_the_difficulty() {
    let mut hardest = (0, 0);
    for seed in 0..60 {
        let mut w = SimulationWorld::new_with_seed(seed);
        let (_, ctx) = w.item_birth_context(BranchId::Gehennom, 5, true);
        assert_eq!(ctx.level_difficulty, 10);
        let place = Birthplace {
            branch: BranchId::Gehennom,
            depth: 5,
            in_mklev: true,
        };
        let m = w.rndmonnum(place);
        hardest.0 = hardest.0.max(w.ruleset.monsters[m].difficulty);
        let at = w.level.rooms[0].center();
        let at = Coord::new_unchecked(at.x + 1, at.y);
        (w.current_branch, w.depth) = (BranchId::Gehennom, 5);
        let born = w.makemon(None, Some(at), MmFlags::NOGRP, &mut Vec::new());
        if let Some(id) = born {
            let def = w.ruleset.monster_for_actor(&w.arena.actors[id]);
            hardest.1 = hardest.1.max(def.expect("vanilla").difficulty);
        }
    }
    assert_eq!(hardest, (5, 5));
}

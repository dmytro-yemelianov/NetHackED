//! A new game walked down through every level of every dungeon it has: nobody may be told of a
//! fault by a panic, and she always arrives on a square of the map.

use super::*;
use nethacked_core::ActionAst;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::Prop;
use nethacked_types::{Coord, Tile};

/// A hero nothing on the way kills, who has her Quest.
pub(super) fn hardy(w: &mut SimulationWorld) {
    let hero = &mut w.arena.actors[w.player_id];
    (hero.hp, hero.max_hp) = (30_000, 30_000);
    hero.level = 30;
    for prop in [
        Prop::Antimagic,
        Prop::Reflecting,
        Prop::StoneRes,
        Prop::DisintRes,
        Prop::PoisonRes,
        Prop::SickRes,
        Prop::Unchanging,
        Prop::FreeAction,
        Prop::DrainRes,
    ] {
        w.set_intrinsic(prop, FROMOUTSIDE);
    }
    w.pending = None; // "Call a scroll labeled ...:"
    w.quest_state.progress = nethacked_core::QuestProgress::Assigned;
    w.alignment_record = 50; // C is_pure
}

/// What is wrong with her on the level she came to.
pub(super) fn faults(w: &SimulationWorld) -> Vec<String> {
    let mut faults = Vec::new();
    let here = w.hero_coord();
    let tile = w.level.get_tile(here);
    if here.x == 0 || (tile.is_obstructed() && !matches!(tile, Tile::Tree { .. })) {
        faults.push(format!("in {tile:?} at {here:?}"));
    }
    if w.level.stairs.is_empty() && !w.in_endgame() && !w.single_level_branch(w.u_uz()) {
        faults.push("no stairs".into());
    }
    if w.ending.game.is_some() {
        faults.push(format!("the game is over: {:?}", w.ending.game));
    }
    faults
}

/// A few turns on the level, then the level she is on saved, loaded and compared.
pub(super) fn stays(w: &mut SimulationWorld, saved: bool) {
    for _ in 0..3 {
        hardy(w);
        w.step_player_action(ActionAst::Search);
    }
    if !saved {
        return;
    }
    let save = w.to_save_json().unwrap();
    let loaded = SimulationWorld::from_save_json(&save, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    let value = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
    let (a, b) = (value(&save), value(&loaded.to_save_json().unwrap()));
    for (key, was) in a.as_object().unwrap() {
        if key == "object_timers" {
            continue; // C's restore turns those of one turn round
        }
        assert!(b.get(key) == Some(was), "{key}: {was} {:?}", b.get(key));
    }
    assert_eq!(loaded.level.stairs, w.level.stairs);
}

/// She goes down the stairs at `at`, freed from what holds her; what she is told when the
/// stairs do not take her. A monster may hold her helpless for some turns.
fn goes_down(w: &mut SimulationWorld, at: Coord) -> Option<String> {
    let (from, mut told) = (w.depth, Vec::new());
    for _ in 0..40 {
        hardy(w);
        if let Some(mon) = w.plight.ustuck {
            w.unstuck(mon, &mut Vec::new());
            w.mongone(mon, &mut Vec::new());
        }
        w.u_on_newpos(at);
        told.extend(w.step_player_action(ActionAst::Descend));
        if w.depth != from {
            return None;
        }
    }
    let lines = told.iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text.as_str()),
        _ => None,
    });
    Some(lines.collect::<Vec<_>>().join(" "))
}

/// There is no way into the endgame without the Amulet; with it she comes to the Plane of Earth
/// whichever level she asked for, and every other level is gone.
fn goes_to_the_endgame(w: &mut SimulationWorld) -> Vec<String> {
    let (how, uz) = (Arrival::default(), w.u_uz());
    let first = (BranchId::ElementalPlanes, 1);
    w.goto_level_by(first.0, first.1, how, &mut Vec::new());
    assert_eq!(w.u_uz(), uz, "without the Amulet");
    let amulet = nethacked_arena::ItemLocation::CarriedBy(w.player_id);
    let amulet = nethacked_data::create_item_record(
        nethacked_data::ItemKindId::AMULET_OF_YENDOR,
        amulet,
        nethacked_types::Buc::Uncursed,
    );
    w.arena.spawn_item(amulet);
    w.goto_level_by(first.0, first.1, how, &mut Vec::new());
    assert!(w.is_earthlevel(), "{:?}", w.u_uz());
    assert!(w.stored_levels.is_empty() && w.stored_worms.is_empty());
    let faults = faults(w);
    stays(w, true);
    faults
}

/// Every level of `seed`'s game, first down from the first, then back up one.
fn walk(seed: u64) -> Vec<String> {
    let mut w = SimulationWorld::new_with_seed(seed);
    let mut wrong = Vec::new();
    // Fort Ludios has its portal somewhere, though this game may not have made it
    let ludios = |b: &&mut crate::dungeon::Branch| b.end2.dnum == BranchId::FortLudios as i16;
    for dnum in 0..=7usize {
        let branch = BranchId::ALL[dnum];
        let last = w.dunlevs_in_dungeon(branch);
        let how = Arrival::default();
        if branch == BranchId::FortLudios {
            let br = w.dungeon.branches.iter_mut().find(ludios).unwrap();
            if br.end1.dnum != 0 {
                (br.end1.dnum, br.end1.dlevel) = (0, 12);
            }
        }
        if branch == BranchId::ElementalPlanes {
            wrong.extend(goes_to_the_endgame(&mut w));
        }
        for depth in 1..=last {
            hardy(&mut w);
            let begun = std::time::Instant::now();
            let down = w.stairway_find_type_dir(false, false);
            let next = depth > 1 && (w.current_branch, w.depth + 1) == (branch, depth);
            match down.filter(|_| next) {
                // by the command, from her stairs
                Some(s) if s.tolev == (dnum as i16, depth as i16) => {
                    wrong.extend(goes_down(&mut w, crate::mklev::coord_of(&s)));
                }
                _ => w.goto_level_by(branch, depth, how, &mut Vec::new()),
            }
            if std::env::var("WALK_TIMES").is_ok() {
                eprintln!(
                    "{seed} {branch:?} {depth} {} {:?}",
                    w.dungeon.def(w.u_uz()).num_dunlevs,
                    begun.elapsed()
                );
            }
            let at = format!("seed {seed} {branch:?} {depth}");
            if (w.current_branch, w.depth) != (branch, depth) {
                wrong.push(format!("{at}: on {:?} {}", w.current_branch, w.depth));
                w.goto_level_by(branch, depth, how, &mut Vec::new());
            }
            wrong.extend(faults(&w).iter().map(|f| format!("{at}: {f}")));
            stays(&mut w, depth == last);
        }
    }
    wrong
}

#[test]
fn a_new_game_is_walked_through_every_branch() {
    let seeds: u64 = std::env::var("WALK_SEEDS").map_or(1, |n| n.parse().unwrap());
    let wrong: Vec<String> = (std::env::var("WALK_FROM").map_or(1, |n| n.parse().unwrap())..=seeds)
        .flat_map(walk)
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

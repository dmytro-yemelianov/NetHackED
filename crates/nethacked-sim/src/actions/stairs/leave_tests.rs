//! What a level keeps of the moment she leaves it, and what does not happen to a hero who dies
//! on the way.

use nethacked_arena::{ActorId, DLevel, Egd, FakeCorridor, ItemLocation};
use nethacked_core::ActionAst;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_types::{BranchId, Coord, Direction, Tile, TrapRecord, TrapType};

use super::walk_tests::hardy;
use super::*;
use crate::mon_types::MmFlags;

const HERE: Coord = Coord::new_unchecked(20, 10);
const EAST: Coord = Coord::new_unchecked(21, 10);

/// The hero alone on the first level, a dark one of rock with a passage of `len` squares from
/// `HERE` to the east.
fn passage(len: usize) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(1);
    hardy(&mut w);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.arena
        .items
        .retain(|_, i| !matches!(i.location, ItemLocation::Floor(_)));
    w.clear_level_structures();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Stone);
    w.level.is_dark = true;
    for x in 0..len {
        let at = Coord::new_unchecked(HERE.x + x, HERE.y);
        w.level.set_tile(at, Tile::Corr);
    }
    w.arena.actors[pid].coord = HERE;
    w.moveloop.debug_mongen = false;
    w.vision_recalc();
    w.update_memory();
    w
}

fn monster(w: &mut SimulationWorld, m: M, at: Coord) -> ActorId {
    let ptr = w.species_index(m);
    let flags = MmFlags(MmFlags::NO_MINVENT.0 | MmFlags::NOGRP.0);
    w.makemon(ptr, Some(at), flags, &mut Vec::new()).unwrap()
}

fn goes(w: &mut SimulationWorld, depth: usize) {
    hardy(w);
    let how = Arrival::default();
    w.goto_level_by(BranchId::DungeonsOfDoom, depth, how, &mut Vec::new());
    assert_eq!(w.depth, depth);
}

/// GR24-2. A guard whose work is done waits at <0,0> until his corridor is gone. He is of the
/// level of his vault: he stays there when she leaves, and goes on with it when she is back.
// C: dog.c keepdogs, keep_mon_accessible; vault.c clear_fcorr
#[test]
fn a_parked_guard_stays_with_his_level() {
    let mut w = passage(3);
    let corridor = Coord::new_unchecked(40, 10);
    w.level.set_tile(corridor, Tile::Corr);
    let grd = monster(&mut w, M::GUARD, corridor);
    let mut egd = Egd::newegd(0);
    egd.gdlevel = DLevel { dnum: 0, dlevel: 1 };
    egd.gddone = true;
    egd.fcend = 1;
    egd.fakecorr[0] = FakeCorridor {
        fx: corridor.x as i16,
        fy: corridor.y as i16,
        ..FakeCorridor::default() // stone
    };
    w.arena.actors[grd].mon.isgd = true;
    w.arena.actors[grd].mon.egd = Some(egd);
    w.parkguard(grd);

    let guards = |w: &SimulationWorld| {
        let on = w.arena.actors.values().filter(|a| a.mon.isgd);
        let away = w.migrating.iter().filter(|mm| mm.actor.mon.isgd);
        (on.map(|a| a.coord).collect::<Vec<_>>(), away.count())
    };
    let parked = Coord::new_unchecked(0, 0);
    assert_eq!(guards(&w), (vec![parked], 0));
    for depth in [2, 3, 2] {
        goes(&mut w, depth);
        assert_eq!(guards(&w), (vec![], 0), "level {depth}");
    }
    goes(&mut w, 1);
    assert_eq!(guards(&w), (vec![parked], 0));
    assert_eq!(*w.level.get_tile(corridor), Tile::Corr);
    for _ in 0..2 {
        w.step_player_action(ActionAst::Search);
    }
    assert_eq!(*w.level.get_tile(corridor), Tile::Stone);
    assert_eq!(guards(&w), (vec![], 0));
}

/// GR24-3. The step that takes her off the level shows her what is beside her new square, and
/// the trap: the map and the overview keep both.
// C: hack.c domove_core (newsym, vision_recalc before spoteffects); do.c goto_level
#[test]
fn the_last_step_on_a_level_is_remembered() {
    let mut w = passage(2);
    let first = w.u_uz();
    w.init_mapseen(first);
    let beside = Coord::new_unchecked(EAST.x + 1, EAST.y);
    let fountain = Tile::Fountain {
        looted: false,
        blessed: false,
        warned: false,
    };
    w.level.set_tile(beside, fountain);
    let trap = TrapRecord::new(TrapType::TrapDoor, EAST);
    w.level.traps.insert(EAST, trap);
    assert!(!w.level.last_seen.contains_key(&beside), "it is dark");
    w.step_player_action(ActionAst::Move(Direction::East));
    assert!(w.depth > 1, "she fell");
    let left = &w.stored_levels.iter().find(|(k, _)| k.1 == 1).unwrap().1;
    assert_eq!(left.level.memory.get(&beside).map(|g| g.0), Some('{'));
    assert_eq!(left.level.memory.get(&EAST).map(|g| g.0), Some('^'));
    let rows = w.overview_rows(-1, 0);
    let told = rows.iter().any(|r| r.text.contains("A fountain"));
    assert!(told, "{rows:?}");
}

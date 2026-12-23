//! Places for the agent's tests to stand on: a dungeon whose branches lie where the test wants
//! them, a floor round the hero, and stairs.
#![allow(dead_code)] // each test file uses its own part

use nethacked_agent::AgentSession;
use nethacked_sim::SimulationWorld;
use nethacked_types::{BranchId, Coord, Tile};

/// Give `w` the dungeon of a game whose Mines are entered at 3 and whose Sokoban is entered
/// 6 deep, in place of its own.
pub fn made(w: &mut SimulationWorld) {
    let entered = |w: &SimulationWorld, to: BranchId| {
        let mut branches = w.dungeon.branches.iter();
        let branch = branches.find(|b| b.end2.dnum == to as i16);
        branch.unwrap().end1.dlevel
    };
    let mut games = (1..).map(SimulationWorld::new_with_seed);
    let fits = |w: &SimulationWorld| {
        entered(w, BranchId::GnomishMines) == 3 && entered(w, BranchId::Sokoban) == 7
    };
    w.dungeon = games.find(fits).unwrap().dungeon;
}

/// The hero alone in the middle of a lit floor of 21 by 11, with nothing on it.
pub fn open_floor(w: &mut SimulationWorld) {
    let hero = w.player_id;
    w.arena.actors.retain(|id, _| id == hero);
    let pack = w.arena.items_carried_by(hero);
    w.arena.items.retain(|id, _| pack.contains(&id));
    w.level.traps.clear();
    w.level.engravings.clear();
    w.level.rooms.clear();
    w.level.lit = None;
    w.level.is_dark = false;
    for (x, y) in (30..=50).flat_map(|x| (5..=15).map(move |y| (x, y))) {
        w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
    }
    w.arena.actors[hero].coord = Coord::new_unchecked(40, 10);
}

/// A game in the dev mode whose hero stands on an open floor.
pub fn dev_on_open_floor(seed: u64) -> AgentSession {
    let mut w = SimulationWorld::new_with_seed(seed);
    open_floor(&mut w);
    let mut s = AgentSession::new_with_world(w).unwrap();
    s.set_dev(true);
    s
}

/// Stairs at `at` to the next level of the same dungeon.
pub fn stairs_at(w: &mut SimulationWorld, at: Coord, up: bool) {
    let dlevel = w.depth as i16 + if up { -1 } else { 1 };
    let dnum = w.current_branch as i16;
    w.level.set_tile(at, Tile::Stairs { up });
    w.stairway_add(at, up, false, nethacked_arena::DLevel { dnum, dlevel });
}

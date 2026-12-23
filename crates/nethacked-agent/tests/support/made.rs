//! A world that stands on C's levels, for the agent's tests: the dungeon `init_dungeons` makes in a
//! world of its own, so the draws of the one under test stay as they were.

use nethacked_sim::SimulationWorld;

/// Give `w` the dungeon of a game of seed 2 (the Mines entered at 3, Sokoban at
/// `soko4`, 6 deep), in place of any it has.
pub fn made(w: &mut SimulationWorld) {
    let mut other = SimulationWorld::new_with_seed(2);
    other.init_dungeons();
    w.dungeon = other.dungeon;
}

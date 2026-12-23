//! L1: the level's frame against C's levels.

#[path = "support/isaac64.rs"]
mod isaac64;
use nethacked_sim::oracle::{self, level_diffs, replay_level, LevelMode, LevelTrace};
use nethacked_types::{BranchId, Coord, Tile};

fn trace(name: &str) -> LevelTrace {
    LevelTrace::parse(&oracle::load(&format!("levels/{name}")))
}

#[test]

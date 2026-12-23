//! The level traces of M6b (`tests/oracle/traces/levels`, README *Levels and the dungeon*)
//! and their replay, for the cards of wave 1.
//!
//! The engine makes the level that C made, from the raw numbers of C's generator (the test
//! seeds its ISAAC64 from the mark's `seed=`); every draw it makes is written down and
//! compared with C's, then the level with C's block.

mod compare;
mod draws;
mod dungeon;
mod gen;
mod install;
pub(super) use install::stair;
mod rooms;
mod run;
mod steps;
mod trace;
mod world;

pub use compare::level_diffs;
pub use dungeon::{replay_dungeon, replay_dungeon_with, DungeonGame};
pub(super) use gen::RawGen;
pub use run::{replay_level, replay_level_with, LevelMode, LevelReport, Reach};
pub use trace::{LevelTrace, Made, Mark, Seg};

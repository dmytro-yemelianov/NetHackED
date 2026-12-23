//! C `dungeon.c`: the dungeon of one game and the questions asked of it. X1 writes the state and the
//! queries the engine had already; D1 makes the dungeon.

mod levels;
mod make;
mod mapseen;
mod named;
mod place;
mod proto;
mod queries;
mod state;
mod travel;

pub(crate) use place::MAXLEVEL;
pub(crate) use queries::{branch_level, d_level};

pub use mapseen::{Cemetery, MapSeen, MapSeenFeat, MapSeenFlags, MapSeenRoom};
pub use state::{Branch, BranchType, DFlags, DgnTopology, Dungeon, DungeonDef, SLevel};

#[cfg(all(test, feature = "oracle"))]
mod tests;

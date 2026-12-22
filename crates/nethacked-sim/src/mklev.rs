//! Level making (mklev.c, mkroom.c, stairs.c): cards L1, L2 and L3. X1 holds the stubs the other
//! lanes call; each card replaces its own file.

mod furnish;
use std::collections::HashSet;

use nethacked_types::Coord;

mod corridor;
mod create;
mod door;
mod fill;
mod make;
mod niche;
mod ordinary;
mod rect;
mod rooms;
mod somexy;
mod special;
mod stairs;
mod topology;
pub(crate) use make::DUST;

/// C's secret corridors (`SCORR`) of the level being made: stone to the engine.
// not modelled: a secret corridor, which searching finds (M6)
pub type Scorr = HashSet<Coord>;

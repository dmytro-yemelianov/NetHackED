//! Level making (mklev.c, mkroom.c, stairs.c): cards L1, L2 and L3. X1 holds the stubs the other
//! lanes call; each card replaces its own file.

mod corridor;
mod create;
mod door;
mod feel;
mod fill;
mod furnish;
mod make;
mod minerals;
mod niche;
mod ordinary;
mod qsort;
mod rect;
pub mod rogue;
mod rooms;
mod somexy;
mod special;
mod stairs;
mod topology;
mod traps;
mod zoo;
pub(crate) use create::RoomSpec;
pub(crate) use make::DUST;
pub(crate) use stairs::coord_of;
pub(crate) use traps::{
    MktrapWhere, MKTRAP_MAZEFLAG, MKTRAP_NOSPIDERONWEB, MKTRAP_NOVICTIM, MKTRAP_SEEN, TRAPNUM,
};

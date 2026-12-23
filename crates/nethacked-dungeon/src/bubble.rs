//! The bubbles of the Plane of Water and the clouds of the Plane of Air, as a
//! level keeps them.

use serde::{Deserialize, Serialize};

/// C `struct bubble` (hack.h:153). The list's order is that of
/// [`crate::DungeonLevel::bubbles`]: the first is `svb.bbubbles`, the last
/// `ge.ebubbles`. C's `cons`, what a bubble carries, is empty between two
/// moves and is not kept.
// C: hack.h struct bubble
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bubble {
    /// Coordinates of the upper left corner.
    pub x: i32,
    pub y: i32,
    /// The general direction of the bubble's movement.
    pub dx: i32,
    pub dy: i32,
    /// The bit mask: the width, the height, then one row of bits for each,
    /// the lowest bit the leftmost.
    pub bm: Vec<u8>,
}

//! C's `drawbridgemask` (rm.h): which way a drawbridge's portcullis is, and
//! what its span covers.

use serde::{Deserialize, Serialize};

use crate::Tile;

/// C `DB_NORTH` to `DB_WEST`: the way from the drawbridge to its portcullis.
// C: rm.h DB_DIR
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DbDir {
    North = 0,
    South = 1,
    East = 2,
    West = 3,
}

/// C `DB_MOAT`, `DB_LAVA`, `DB_ICE`, `DB_FLOOR`: what is under the span.
// C: rm.h DB_UNDER
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DbUnder {
    Moat = 0,
    Lava = 4,
    Ice = 8,
    Floor = 16,
}

impl Tile {
    /// A drawbridge of C's `drawbridgemask`; `open` is `DRAWBRIDGE_DOWN`.
    pub fn drawbridge_of(open: bool, mask: u8) -> Tile {
        let dir = match mask & 3 {
            0 => DbDir::North,
            1 => DbDir::South,
            2 => DbDir::East,
            _ => DbDir::West,
        };
        let under = match mask & 28 {
            4 => DbUnder::Lava,
            8 => DbUnder::Ice,
            16 => DbUnder::Floor,
            _ => DbUnder::Moat,
        };
        Tile::Drawbridge { open, dir, under }
    }
}

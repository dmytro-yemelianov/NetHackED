//! C's wall types (rm.h `enum levl_typ_types`, `VWALL` to `TRWALL`).

use serde::{Deserialize, Serialize};

use crate::Tile;

/// Which of C's walls a [`Tile::Wall`] is; `as u8` is its `typ`.
// C: rm.h levl_typ_types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WallType {
    Vertical = 1,
    Horizontal = 2,
    TlCorner = 3,
    TrCorner = 4,
    BlCorner = 5,
    BrCorner = 6,
    CrossWall = 7,
    TuWall = 8,
    TdWall = 9,
    TlWall = 10,
    TrWall = 11,
}

impl WallType {
    /// Every wall in the order of its `typ`.
    pub const ALL: [WallType; 11] = [
        WallType::Vertical,
        WallType::Horizontal,
        WallType::TlCorner,
        WallType::TrCorner,
        WallType::BlCorner,
        WallType::BrCorner,
        WallType::CrossWall,
        WallType::TuWall,
        WallType::TdWall,
        WallType::TlWall,
        WallType::TrWall,
    ];

    /// The wall of C's `typ`, if it is one of these.
    pub fn from_typ(typ: u8) -> Option<WallType> {
        Self::ALL.get(usize::from(typ).checked_sub(1)?).copied()
    }

    /// `HWALL`: what the callers that know two walls ask.
    pub fn horizontal(self) -> bool {
        self == WallType::Horizontal
    }
}

impl Tile {
    /// C `VWALL`.
    pub const VWALL: Tile = Tile::Wall {
        typ: WallType::Vertical,
    };
    /// C `HWALL`.
    pub const HWALL: Tile = Tile::Wall {
        typ: WallType::Horizontal,
    };

    /// `HWALL` or `VWALL`, the two the makers make.
    pub const fn wall(horizontal: bool) -> Tile {
        if horizontal {
            Tile::HWALL
        } else {
            Tile::VWALL
        }
    }
}

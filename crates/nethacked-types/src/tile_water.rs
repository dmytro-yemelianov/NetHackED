//! C's water and lava tests on a [`Tile`] (C `is_pool`, `is_ice`,
//! `is_lava`), shared by the engine's copies.

use crate::{DbUnder, Tile};

impl Tile {
    /// C `is_pool`: water, moats, walls of water and a moat under a raised
    /// drawbridge.
    // C: dbridge.c is_pool
    pub fn is_pool(&self) -> bool {
        matches!(self, Tile::Pool | Tile::Water) || self.is_moat()
    }

    /// C `is_ice`: ice, or a raised drawbridge over it.
    // C: dbridge.c is_ice
    pub fn is_ice(&self) -> bool {
        matches!(self, Tile::Ice { .. }) || self.spans(DbUnder::Ice)
    }

    /// C `is_lava`: lava, walls of lava, or a raised drawbridge over lava.
    // C: dbridge.c is_lava
    pub fn is_lava(&self) -> bool {
        matches!(self, Tile::Lava | Tile::LavaWall) || self.spans(DbUnder::Lava)
    }

    /// C `is_moat`: a moat, or a raised drawbridge over one.
    // not modelled: Is_juiblex_level, whose MOATs are no moat (M6c)
    // C: dbridge.c is_moat
    pub fn is_moat(&self) -> bool {
        matches!(self, Tile::Moat) || self.spans(DbUnder::Moat)
    }

    /// A raised drawbridge over `what`.
    fn spans(&self, what: DbUnder) -> bool {
        matches!(self, Tile::Drawbridge { open: false, under, .. } if *under == what)
    }

    /// C `is_waterwall`: a wall of water.
    // C: dbridge.c is_waterwall
    pub fn is_waterwall(&self) -> bool {
        matches!(self, Tile::Water)
    }

    /// C `CAN_OVERWRITE_TERRAIN(typ)` (rm.h): not stairs, not a ladder.
    // C: rm.h CAN_OVERWRITE_TERRAIN
    pub fn can_overwrite_terrain(&self) -> bool {
        !matches!(
            self,
            Tile::Stairs { .. } | Tile::BranchStairs { .. } | Tile::Ladder { .. }
        )
    }
}

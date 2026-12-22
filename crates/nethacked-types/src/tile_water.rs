//! C's water and lava tests on a [`Tile`] (C `is_pool`, `is_ice`,
//! `is_lava`), shared by the engine's copies.

use crate::Tile;

impl Tile {
    /// C `is_pool`: water, moats, walls of water and what a raised drawbridge
    /// spans.
    // C: dbridge.c is_pool
    pub fn is_pool(&self) -> bool {
        matches!(self, Tile::Pool | Tile::Water) || self.is_moat()
    }

    /// C `is_ice`.
    pub fn is_ice(&self) -> bool {
        matches!(self, Tile::Ice { .. })
    }

    /// C `is_lava`: lava and walls of lava.
    pub fn is_lava(&self) -> bool {
        matches!(self, Tile::Lava | Tile::LavaWall)
    }

    /// C `is_moat`: a moat, or a raised drawbridge, which here always spans
    /// one.
    // not modelled: Is_juiblex_level, whose MOATs are no moat (M6c); the
    // `DB_UNDER` of a raised drawbridge over ice, lava or floor (M6b)
    // C: dbridge.c is_moat
    pub fn is_moat(&self) -> bool {
        matches!(self, Tile::Moat | Tile::Drawbridge { open: false })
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

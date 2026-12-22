//! C's water and lava tests on a [`Tile`] (C `is_pool`, `is_ice`,
//! `is_lava`), shared by the engine's copies.

use crate::Tile;

impl Tile {
    /// C `is_pool`: water, moats and walls of water.
    pub fn is_pool(&self) -> bool {
        matches!(self, Tile::Moat | Tile::Pool | Tile::Water)
    }

    /// C `is_ice`.
    pub fn is_ice(&self) -> bool {
        matches!(self, Tile::Ice { .. })
    }

    /// C `is_lava`: lava and walls of lava.
    pub fn is_lava(&self) -> bool {
        matches!(self, Tile::Lava | Tile::LavaWall)
    }
}

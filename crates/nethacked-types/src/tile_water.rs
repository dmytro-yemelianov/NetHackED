//! C's water and lava tests on a [`Tile`] (C `is_pool`, `is_ice`,
//! `is_lava`), shared by the engine's copies.

use crate::Tile;

impl Tile {
    /// C `is_pool`: the engine's water, moats and unfrozen pools.
    pub fn is_pool(&self) -> bool {
        matches!(self, Tile::Moat | Tile::Pool { frozen: false })
    }

    /// C `is_ice`: a frozen pool.
    pub fn is_ice(&self) -> bool {
        matches!(self, Tile::Pool { frozen: true })
    }

    /// C `is_lava`.
    pub fn is_lava(&self) -> bool {
        matches!(self, Tile::Lava)
    }
}

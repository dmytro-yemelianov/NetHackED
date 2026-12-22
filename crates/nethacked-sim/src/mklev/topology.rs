//! What a square of a level being made is (C's `typ` read from the engine's `Tile`), and which
//! room it belongs to (`topologize`).

use nethacked_types::{Coord, Tile};

use super::Scorr;
use crate::world::SimulationWorld;

/// C `IS_OBSTRUCTED(typ)` (`typ < POOL`, rm.h:119): stone, walls and secret doors; a secret
/// corridor is stone to the engine. The engine has no trees.
// C: rm.h IS_OBSTRUCTED
pub(super) fn is_obstructed(tile: &Tile) -> bool {
    tile.is_obstructed()
}

/// C `IS_DOOR(typ) || typ == SDOOR`.
pub(super) fn is_any_door(tile: &Tile) -> bool {
    matches!(tile, Tile::Door { .. } | Tile::SecretDoor { .. })
}

/// C `IS_FURNITURE(typ)` (rm.h:138).
// C: rm.h IS_FURNITURE
pub(super) fn is_furniture(tile: &Tile) -> bool {
    tile.is_furniture()
}

impl SimulationWorld {
    /// The `Tile` at C's `x, y`, `None` off the map (C `!isok(x, y)`).
    pub(super) fn tile_xy(&self, x: i32, y: i32) -> Option<&Tile> {
        crate::monmove::isok(x, y).map(|c| self.level.get_tile(c))
    }

    /// C `levl[x][y].typ == STONE` while the level is made: a secret corridor is not.
    pub(super) fn is_stone(&self, x: i32, y: i32, scorr: &Scorr) -> bool {
        let at = Coord::new_unchecked(x as usize, y as usize);
        matches!(self.level.get_tile(at), Tile::Stone) && !scorr.contains(&at)
    }

    /// C `occupied(x, y)`: a trap, furniture, lava or water is there.
    // C: mklev.c occupied
    pub fn occupied(&self, at: Coord) -> bool {
        let tile = self.level.get_tile(at);
        self.trap_at(at).is_some()
            || is_furniture(tile)
            || tile.is_lava()
            || self.is_pool(at)
            || self.invocation_pos(at)
    }

    /// C `topologize(croom)`: the squares of room `idx` and of its walls know the room.
    // not modelled: the subrooms, which only special levels and themed rooms make (M6)
    // C: mklev.c topologize
    pub fn topologize(&mut self, idx: usize) {
        self.level.topologize(idx);
    }
}

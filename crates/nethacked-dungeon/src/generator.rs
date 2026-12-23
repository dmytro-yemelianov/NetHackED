//! A room of tests and of the staging of scenes.

use nethacked_types::{Coord, Tile};

use crate::level::DungeonLevel;
use crate::room::Rect;

/// Carve a rectangular room into the level.
pub fn carve_room(level: &mut DungeonLevel, rect: &Rect) {
    for x in rect.x1..=rect.x2 {
        for y in rect.y1..=rect.y2 {
            let is_border = x == rect.x1 || x == rect.x2 || y == rect.y1 || y == rect.y2;
            let coord = Coord::new_unchecked(x, y);
            if is_border {
                level.set_tile(coord, Tile::wall(y == rect.y1 || y == rect.y2));
            } else {
                level.set_tile(coord, Tile::Room);
            }
        }
    }
}

//! Procedural room-and-corridor dungeon generator.

use nethacked_types::{Coord, Tile};
use rand::Rng;

use crate::level::DungeonLevel;
use crate::room::Rect;

/// Carve a rectangular room into the level.
pub fn carve_room(level: &mut DungeonLevel, rect: &Rect) {
    for x in rect.x1..=rect.x2 {
        for y in rect.y1..=rect.y2 {
            let is_border = x == rect.x1 || x == rect.x2 || y == rect.y1 || y == rect.y2;
            let coord = Coord::new_unchecked(x, y);
            if is_border {
                level.set_tile(
                    coord,
                    Tile::Wall {
                        horizontal: y == rect.y1 || y == rect.y2,
                    },
                );
            } else {
                level.set_tile(coord, Tile::Room);
            }
        }
    }
}

/// Carve a horizontal corridor.
pub fn carve_h_corr(level: &mut DungeonLevel, x1: usize, x2: usize, y: usize) {
    let min = x1.min(x2);
    let max = x1.max(x2);
    for x in min..=max {
        let c = Coord::new_unchecked(x, y);
        if !matches!(level.get_tile(c), Tile::Room) {
            level.set_tile(c, Tile::Corr);
        }
    }
}

/// Carve a vertical corridor.
pub fn carve_v_corr(level: &mut DungeonLevel, y1: usize, y2: usize, x: usize) {
    let min = y1.min(y2);
    let max = y1.max(y2);
    for y in min..=max {
        let c = Coord::new_unchecked(x, y);
        if !matches!(level.get_tile(c), Tile::Room) {
            level.set_tile(c, Tile::Corr);
        }
    }
}

/// Verify reachability between stairs up and stairs down using BFS.
pub fn validate_stair_connectivity(level: &DungeonLevel) -> bool {
    level.stairs_up == level.stairs_down
        || crate::reach::reachable_from(level, level.stairs_up).contains(&level.stairs_down)
}

pub fn generate_wizards_tower<R: Rng>(_rng: &mut R) -> DungeonLevel {
    let mut level = DungeonLevel::new_solid(Tile::Stone);
    level.set_tile(Coord::new_unchecked(40, 10), Tile::Stairs { up: false });
    level.stairs_down = Coord::new_unchecked(40, 10);
    level
}

pub fn generate_vlads_tower<R: Rng>(_rng: &mut R) -> DungeonLevel {
    let mut level = DungeonLevel::new_solid(Tile::Stone);
    level.set_tile(Coord::new_unchecked(40, 10), Tile::Stairs { up: false });
    level.stairs_down = Coord::new_unchecked(40, 10);
    level
}

pub fn generate_fort_ludios<R: Rng>(_rng: &mut R) -> DungeonLevel {
    let mut level = DungeonLevel::new_solid(Tile::Stone);
    level.set_tile(Coord::new_unchecked(40, 10), Tile::Stairs { up: true });
    level.stairs_up = Coord::new_unchecked(40, 10);
    level
}

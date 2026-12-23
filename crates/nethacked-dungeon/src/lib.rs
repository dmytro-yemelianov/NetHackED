//! Dungeon Grid, Field of View (FOV), and Procedural Generation for NetHackED.

pub mod bubble;
pub mod compact;
mod compact_tile;
pub mod generator;
pub mod last_seen;
pub mod level;
mod level_flags;
mod level_rooms;
pub mod raycast;
pub mod reach;
pub mod region;
pub mod room;
mod seen_state;
pub mod vision;

pub use bubble::Bubble;
pub use compact::compact_level;
pub use generator::carve_room;
pub use last_seen::{LastSeen, SeenGround, SeenObject, SeenShape};
pub use level::{Damage, DungeonLevel, LevelFlags, Posed, SqRoom, Stairway, Utrack, UTSZ};
pub use level_rooms::{WM_MASK, W_NONDIGGABLE, W_NONPASSWALL};
pub use raycast::trace_beam_path;
pub use reach::{find_free_floor, reachable_from, reachable_from_with};
pub use room::{DestArea, ExclusionZone, Rect, Room, RoomType};
pub use seen_state::{SeenLock, SeenShop, SeenState, SeenWear};
pub use vision::{circle_squares, clear_path, view_from, ClearGrid, Squares};

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_types::{Coord, Direction, Tile, ROWNO};

    #[test]
    fn test_beam_wall_reflection() {
        let mut level = DungeonLevel::new_solid(Tile::Room);
        for y in 0..ROWNO {
            level.set_tile(Coord::new(15, y).unwrap(), Tile::VWALL);
        }

        let origin = Coord::new(12, 10).unwrap();
        let path = trace_beam_path(&level, origin, Direction::East, 6);

        assert!(path.contains(&Coord::new(13, 10).unwrap()));
        assert!(path.contains(&Coord::new(14, 10).unwrap()));
        assert!(!path.contains(&Coord::new(15, 10).unwrap()));
    }
}

//! Dungeon Grid, Field of View (FOV), and Procedural Generation for NetHackED.

pub mod compact;
mod compact_tile;
pub mod endgame;
pub mod gehennom;
pub mod generator;
pub mod last_seen;
pub mod level;
mod level_flags;
mod level_rooms;
pub mod mines;
pub mod quest;
pub mod raycast;
pub mod reach;
pub mod region;
pub mod room;
pub mod sokoban;
pub mod vision;

pub use compact::compact_level;
pub use endgame::{generate_astral_plane, generate_castle_level};
pub use gehennom::{
    generate_gehennom_maze_level, generate_moloch_sanctum_level, generate_valley_of_the_dead,
};
pub use generator::{carve_h_corr, carve_room, carve_v_corr, validate_stair_connectivity};
pub use last_seen::{LastSeen, SeenGround, SeenObject, SeenShape};
pub use level::{Damage, DungeonLevel, LevelFlags, Posed, SqRoom, Stairway, Utrack, UTSZ};
pub use level_rooms::{WM_MASK, W_NONDIGGABLE, W_NONPASSWALL};
pub use mines::{
    generate_mines_cavern_level, generate_mines_end_level, generate_minetown_level, MinetownLayout,
    MINETOWN_TEMPLE,
};
pub use quest::{
    generate_quest_goal_level, generate_quest_home_level, generate_quest_locate_level,
    QuestGoalLayout, QuestHomeLayout,
};
pub use raycast::trace_beam_path;
pub use reach::{find_free_floor, reachable_from, reachable_from_with};
pub use room::{DestArea, ExclusionZone, Rect, Room, RoomType};
pub use sokoban::generate_sokoban_level;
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

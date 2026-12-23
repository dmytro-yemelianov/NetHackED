//! The free floor of a room.

use nethacked_dungeon::*;
use nethacked_types::{Coord, Tile};

#[test]
fn find_free_floor_skips_stairs_and_avoid() {
    let mut l = DungeonLevel::new_solid(Tile::Stone);
    let room = Room::new(Rect::new(10, 5, 10, 5), RoomType::Normal);
    carve_room(&mut l, &room.rect);
    l.rooms.push(room);
    l.stairs_up = Coord::new_unchecked(11, 6);
    l.stairs_down = Coord::new_unchecked(19, 9);
    l.set_tile(l.stairs_up, Tile::Stairs { up: true });
    l.set_tile(l.stairs_down, Tile::Stairs { up: false });
    let avoid = [room.center()];
    let free = find_free_floor(&l, &room.rect, &avoid);
    assert!(!free.is_empty());
    for c in &free {
        assert_eq!(*l.get_tile(*c), Tile::Room);
        assert!(*c != l.stairs_up && *c != l.stairs_down && *c != room.center());
        assert!(room.contains_inner(*c));
    }
}

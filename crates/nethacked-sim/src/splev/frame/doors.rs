//! C `sp_lev.c`: the doors of a level file's map get their way and their rooms.

use nethacked_dungeon::room::{MAXNROFROOMS, ROOMOFFSET};
use nethacked_types::{Coord, Tile, COLNO, ROWNO};

use crate::monmove::isok;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// Whether `is` holds of the square, which is on the level.
    fn isok_and(&self, x: i32, y: i32, is: fn(&Tile) -> bool) -> bool {
        isok(x, y).is_some_and(|c| is(self.level.get_tile(c)))
    }

    /// Which way the door or secret door at the square goes: horizontal with a wall or a door
    /// on its left or right, but not when both of up and down have one.
    // C: sp_lev.c set_door_orientation
    pub fn set_door_orientation(&mut self, x: i32, y: i32) {
        const SIDES: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
        let joins =
            |t: &Tile| t.is_wall() || matches!(t, Tile::Door { .. } | Tile::SecretDoor { .. });
        let mut sides = SIDES.map(|(dx, dy)| self.isok_and(x + dx, y + dy, joins));
        if sides == [false; 4] {
            // out of bounds is an implicit wall; rock that is not wallified yet counts
            // (C IS_DOORJOIN)
            let open = |t: &Tile| !(t.is_obstructed() || matches!(t, Tile::IronBars));
            sides = SIDES.map(|(dx, dy)| !self.isok_and(x + dx, y + dy, open));
        }
        let [wleft, wright, wup, wdown] = sides;
        let at = Coord::new_unchecked(x as usize, y as usize);
        let horizontal = (wleft || wright) && !(wup && wdown);
        if self.level.sq(at).horizontal != horizontal {
            self.level.sq.entry(at).or_default().horizontal = horizontal;
        }
    }

    /// Whether the square is right next to room `droom`, an index of `svr.rooms`.
    // C: sp_lev.c shared_with_room
    fn shared_with_room(&self, x: i32, y: i32, droom: usize) -> bool {
        let (Some(at), Some(room)) = (isok(x, y), self.svr_room(droom)) else {
            return false;
        };
        let rmno = droom + usize::from(ROOMOFFSET);
        let of_room =
            |x: i32, y: i32| isok(x, y).is_some_and(|c| usize::from(self.level.roomno(c)) == rmno);
        if of_room(x, y) && !self.level.sq(at).edge {
            return false;
        }
        // the engine's rooms have their walls in them
        let (lx, hx) = (room.x1 as i32 + 1, room.x2 as i32 - 1);
        let (ly, hy) = (room.y1 as i32 + 1, room.y2 as i32 - 1);
        (of_room(x - 1, y) && x - 1 <= hx)
            || (of_room(x + 1, y) && x + 1 >= lx)
            || (of_room(x, y - 1) && y - 1 <= hy)
            || (of_room(x, y + 1) && y + 1 >= ly)
    }

    /// `droom` is an index of `svr.rooms`.
    // C: sp_lev.c maybe_add_door
    pub fn maybe_add_door(&mut self, x: i32, y: i32, droom: usize) {
        let at = Coord::new_unchecked(x as usize, y as usize);
        // C's `droom->hx >= 0`: the engine's room has its wall there
        let Some(room) = self.svr_room(droom).filter(|r| r.x2 > 0) else {
            return;
        };
        if (!room.irregular && self.inside_room(droom, at))
            || usize::from(self.level.roomno(at)) == droom + usize::from(ROOMOFFSET)
            || self.shared_with_room(x, y, droom)
        {
            self.add_door(at, droom);
        }
    }

    /// Every door of the map is one of its rooms' doors.
    // C: sp_lev.c link_doors_rooms
    pub fn link_doors_rooms(&mut self) {
        for y in 0..ROWNO {
            for x in 0..COLNO {
                let tile = self.level.get_tile(Coord::new_unchecked(x, y));
                if !matches!(tile, Tile::Door { .. } | Tile::SecretDoor { .. }) {
                    continue;
                }
                let (x, y) = (x as i32, y as i32);
                // the door may be of the map, with no `des.door` of its own
                self.set_door_orientation(x, y);
                for tmpi in 0..self.level.nroom {
                    self.maybe_add_door(x, y, tmpi);
                    let room = &self.level.rooms[tmpi];
                    let subrooms = room.sbrooms;
                    for &m in &subrooms[..room.nsubrooms as usize] {
                        self.maybe_add_door(x, y, MAXNROFROOMS + 1 + m as usize);
                    }
                }
            }
        }
    }
}

//! C `mkmap.c`: the regions of a cave are joined by corridors, by rooms that live no longer.

use nethacked_dungeon::room::{rtype::OROOM, MAXNROFROOMS, NO_ROOM, ROOMOFFSET};
use nethacked_dungeon::Room;
use nethacked_types::Tile;

use super::flood::at;
use super::{all, inner};
use crate::splev::lua::mapchr::tile_of_typ;
use crate::world::SimulationWorld;

/// C's `lx, ly, hx, hy` of a room: the engine's has its walls in it.
fn floor(room: &Room) -> (i32, i32, i32, i32) {
    let (x1, y1) = (room.x1 as i32 + 1, room.y1 as i32 + 1);
    (x1, y1, room.x2 as i32 - 1, room.y2 as i32 - 1)
}

/// The middle of a room, for one without a square of its own.
fn middle(room: &Room) -> (i32, i32) {
    let (lx, ly, hx, hy) = floor(room);
    (lx + (hx - lx) / 2, ly + (hy - ly) / 2)
}

impl SimulationWorld {
    /// `join_map` uses temporary rooms; clean up after it.
    // C: mkmap.c join_map_cleanup
    fn join_map_cleanup(&mut self) {
        for c in all() {
            if let Some(sq) = self.level.sq.get_mut(&c) {
                sq.roomno = NO_ROOM;
            }
        }
        self.level.rooms.clear();
        self.level.subrooms.clear();
        self.level.nroom = 0;
    }

    /// Each region of `fg_typ` with more than three squares becomes a room; a smaller one is
    /// erased, so that no hero ends up there with no way out.
    // C: mkmap.c join_map
    fn regions_to_rooms(&mut self, bg_typ: i8, fg_typ: i8) {
        for (x, y) in inner() {
            if self.map_typ(x, y) != fg_typ || self.level.roomno(at(x, y)) != NO_ROOM {
                continue;
            }
            let rmno = self.level.rooms.len() as i32 + i32::from(ROOMOFFSET);
            let found = self.flood_fill_rm(x, y, rmno, false, false);
            if found.n_loc_filled > 3 {
                self.add_room(found.bounds(), false, OROOM, true);
                if let Some(room) = self.level.rooms.last_mut() {
                    room.irregular = true;
                }
                if self.level.rooms.len() >= MAXNROFROOMS * 2 {
                    return;
                }
                continue;
            }
            for sx in found.min_rx..=found.max_rx {
                for sy in found.min_ry..=found.max_ry {
                    if i32::from(self.level.roomno(at(sx, sy))) == rmno {
                        self.put_typ(sx, sy, bg_typ);
                        self.level.sq.entry(at(sx, sy)).or_default().roomno = NO_ROOM;
                    }
                }
            }
        }
    }

    // C: mkmap.c join_map
    pub(super) fn join_map(&mut self, bg_typ: i8, fg_typ: i8) {
        self.regions_to_rooms(bg_typ, fg_typ);
        let tile = |typ| tile_of_typ(typ).unwrap_or(Tile::Stone);
        let (ftyp, btyp) = (tile(fg_typ), tile(bg_typ));
        let rooms = self.level.rooms.clone();
        // the rooms are in the order they were found: no sort_rooms, which would spoil roomno
        let mut croom = 0;
        for croom2 in 1..rooms.len() {
            let (one, two) = (&rooms[croom], &rooms[croom2]);
            // random starting and end locations for the "corridor"
            let (mut sm, mut em) = ((0, 0), (0, 0));
            if !self.somexy_at(one, &mut sm.0, &mut sm.1)
                || !self.somexy_at(two, &mut em.0, &mut em.1)
            {
                // not modelled: impossible("No start/end room loc in join_map.")
                // (interface, M8)
                (sm, em) = (middle(one), middle(two));
            }
            self.dig_corridor(sm, em, false, &ftyp, &btyp);
            // go on from the next region only when the two do not overlap
            let (_, ly, hx, hy) = floor(one);
            let (lx2, ly2, _, hy2) = floor(two);
            if lx2 > hx || ((ly2 > hy || hy2 < ly) && self.rn2(3) != 0) {
                croom = croom2;
            }
        }
        self.join_map_cleanup();
    }

    /// The rooms wholly in `lx <= x < hx`, `ly <= y < hy` are removed, after a map is laid
    /// over them. No C file calls it.
    // C: mkmap.c remove_rooms
    pub fn remove_rooms(&mut self, lx: i32, ly: i32, hx: i32, hy: i32) {
        for i in (0..self.level.rooms.len()).rev() {
            let (rlx, rly, rhx, rhy) = floor(&self.level.rooms[i]);
            if rhx < lx || rlx >= hx || rhy < ly || rly >= hy {
                continue; // no overlap
            }
            // not modelled: impossible("regular room in joined map") of a partial overlap
            // (interface, M8)
            if rlx >= lx && rhx < hx && rly >= ly && rhy < hy {
                self.remove_room(i);
            }
        }
    }

    /// The last room takes the place of room `roomno`, and its squares the number.
    // C: mkmap.c remove_room
    fn remove_room(&mut self, roomno: usize) {
        let Some(maxroom) = self.level.rooms.pop() else {
            return;
        };
        let last = self.level.rooms.len();
        self.level.nroom = last;
        if roomno == last {
            return;
        }
        self.level.rooms[roomno] = maxroom;
        let (lx, ly, hx, hy) = floor(&maxroom);
        for x in lx..=hx {
            for y in ly..=hy {
                if self.level.roomno(at(x, y)) == last as u8 + ROOMOFFSET {
                    let sq = self.level.sq.entry(at(x, y)).or_default();
                    sq.roomno = roomno as u8 + ROOMOFFSET;
                }
            }
        }
    }
}

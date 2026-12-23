//! C `mklev.c` `makerooms`, `add_room`, `add_subroom`, `do_room_or_subroom` and `sort_rooms`:
//! the rooms of an ordinary level, walled and numbered.

use nethacked_dungeon::room::{FILL_NONE, FILL_NORMAL, MAXNROFROOMS, ROOMOFFSET};
use nethacked_dungeon::{Rect, Room, RoomType};
use nethacked_types::{Coord, Tile, WallType, COLNO, ROWNO};

use super::create::RoomSpec;
use super::qsort::qsort;
use crate::events::GameEvent;
use crate::splev::lua::State;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `makerooms()`: rooms in the free rectangles until none is left, and once, when there
    /// are enough, a place for a vault. A dungeon with themes makes its rooms by them; their
    /// state is given back for `themerooms_post_level_generate`.
    // C: mklev.c makerooms
    pub fn makerooms(&mut self, events: &mut Vec<GameEvent>) -> Option<State> {
        let mut themes = self.load_themes(events);
        if let Some(state) = &mut themes {
            self.create_des_coder();
            self.call_themes(state, "pre_themerooms_generate", events);
        }
        let (mut tried_vault, mut themeroom_tries) = (false, 0);
        while self.level.rooms.len() < MAXNROFROOMS - 1 && self.rnd_rect().is_some() {
            let enough = self.level.rooms.len() >= MAXNROFROOMS / 6;
            if enough && self.rn2(2) != 0 && !tried_vault {
                tried_vault = true;
                // C's create_vault leaves the vault's corner in gv.vault_x, gv.vault_y
                self.create_room(RoomSpec::VAULT);
            } else if let Some(state) = &mut themes {
                if !self.call_themes(state, "themerooms_generate", events) {
                    themes = None; // C panics; here the rest are rooms without themes
                    continue;
                }
                if self.making_mut().themeroom_failed {
                    let tries = themeroom_tries;
                    themeroom_tries += 1;
                    if tries > 10 || self.level.rooms.len() >= MAXNROFROOMS / 6 {
                        break;
                    }
                }
            } else if !self.create_room(RoomSpec::ORDINARY) {
                break;
            } else {
                // F198: C's own game makes this room through themerms.lua's des.room, whose
                // build_room (sp_lev.c:2824) topologizes and fills it; C's mklev without
                // themes does neither.
                let idx = self.level.rooms.len() - 1;
                self.topologize(idx);
                self.level.rooms[idx].needfill = FILL_NORMAL;
            }
        }
        if let Some(state) = &mut themes {
            self.reset_xystart_size();
            self.call_themes(state, "post_themerooms_generate", events);
        }
        themes
    }

    /// C `add_room(lowx, lowy, hix, hiy, lit, rtype, special)`: room `nroom` of the level.
    // C: mklev.c add_room
    pub fn add_room(
        &mut self,
        (lowx, lowy, hix, hiy): (i32, i32, i32, i32),
        lit: bool,
        rtype: i8,
        special: bool,
    ) {
        let idx = self.level.rooms.len();
        let room = self.do_room_or_subroom(idx, (lowx, lowy, hix, hiy), lit, rtype, special, true);
        self.level.rooms.push(room);
        self.level.nroom = self.level.rooms.len();
    }

    /// C `add_subroom(proom, lowx, lowy, hix, hiy, lit, rtype, special)`: a room within room
    /// `proom`, kept in `gs.subrooms`.
    // C: mklev.c add_subroom
    pub fn add_subroom(
        &mut self,
        proom: usize,
        (lowx, lowy, hix, hiy): (i32, i32, i32, i32),
        lit: bool,
        rtype: i8,
        special: bool,
    ) {
        let k = self.level.subrooms.len();
        let room = self.do_room_or_subroom(
            MAXNROFROOMS + 1 + k,
            (lowx, lowy, hix, hiy),
            lit,
            rtype,
            special,
            false,
        );
        self.level.subrooms.push(room);
        // it may be a subroom itself
        let parent = self.level.room_mut(proom).expect("a room of the level");
        parent.sbrooms[parent.nsubrooms as usize] = k as i8;
        parent.nsubrooms += 1;
    }

    /// C `do_room_or_subroom(croom, lowx, lowy, hix, hiy, lit, rtype, special, is_room)`: the
    /// room `idx`, lit or not, walled with floor unless `special`.
    // C: mklev.c do_room_or_subroom
    fn do_room_or_subroom(
        &mut self,
        idx: usize,
        (lowx, lowy, hix, hiy): (i32, i32, i32, i32),
        lit: bool,
        rtype: i8,
        special: bool,
        is_room: bool,
    ) -> Room {
        let (lowx, lowy) = (lowx.max(1) as usize, lowy.max(1) as usize);
        let (hix, hiy) = (
            hix.min(COLNO as i32 - 2) as usize,
            hiy.min(ROWNO as i32 - 2) as usize,
        );
        let walls = Rect {
            x1: lowx - 1,
            y1: lowy - 1,
            x2: hix + 1,
            y2: hiy + 1,
        };
        if lit {
            self.light_area(&walls);
        }
        let mut room = Room::new(walls, RoomType::Normal).with_dark(!lit);
        room.roomnoidx = idx as i8;
        room.rtype = rtype;
        room.fdoor = self.level.doors.len() as i32;
        room.needfill = FILL_NONE;
        room.needjoining = !special;
        if !special {
            self.wall_room(&walls, is_room);
            if !is_room {
                // a subroom: its walls join its room's
                let (x1, y1, x2, y2) = (lowx - 1, lowy - 1, hix + 1, hiy + 1);
                self.wallification(x1 as i32, y1 as i32, x2 as i32, y2 as i32);
            }
        }
        room
    }

    /// C `do_room_or_subroom`'s `lit` loop: the room and its walls are lit.
    pub(super) fn light_area(&mut self, r: &Rect) {
        let grid = self
            .level
            .lit
            .get_or_insert_with(|| vec![vec![false; ROWNO]; COLNO]);
        for column in &mut grid[r.x1..=r.x2] {
            column[r.y1..=r.y2].fill(true);
        }
    }

    /// `do_room_or_subroom`'s walls round the floor of `r`: C's `HWALL` rows (their corners
    /// keep `horizontal`), `VWALL` columns, and `ROOM` within.
    fn wall_room(&mut self, r: &Rect, is_room: bool) {
        for x in r.x1..=r.x2 {
            for y in [r.y1, r.y2] {
                self.set_wall(x, y, true);
            }
        }
        for x in [r.x1, r.x2] {
            for y in r.y1 + 1..r.y2 {
                self.set_wall(x, y, false);
            }
        }
        for x in r.x1 + 1..r.x2 {
            for y in r.y1 + 1..r.y2 {
                self.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
            }
        }
        if is_room {
            for (x, y, typ) in [
                (r.x1, r.y1, WallType::TlCorner),
                (r.x2, r.y1, WallType::TrCorner),
                (r.x1, r.y2, WallType::BlCorner),
                (r.x2, r.y2, WallType::BrCorner),
            ] {
                let at = Coord::new_unchecked(x, y);
                self.level.set_tile(at, Tile::Wall { typ });
            }
        }
    }

    /// C `levl[x][y].typ = horizontal ? HWALL : VWALL; levl[x][y].horizontal = horizontal`.
    fn set_wall(&mut self, x: usize, y: usize, horizontal: bool) {
        let at = Coord::new_unchecked(x, y);
        self.level.set_tile(at, Tile::wall(horizontal));
        self.level.sq.entry(at).or_default().horizontal = horizontal;
    }

    /// C `sort_rooms()`: the rooms from left to right, and each square's room number after
    /// them. Two rooms of one `lx` come out as C's `qsort` leaves them.
    // C: mklev.c sort_rooms
    pub fn sort_rooms(&mut self) {
        qsort(&mut self.level.rooms, &|x, y| mkroom_cmp(x, y).cmp(&0));
        let mut ri = [0u8; MAXNROFROOMS + 1];
        for (i, room) in self.level.rooms.iter().enumerate() {
            ri[room.roomnoidx as usize] = i as u8;
        }
        for (at, sq) in self.level.sq.iter_mut() {
            let rno = usize::from(sq.roomno);
            if at.x >= 1 && rno >= usize::from(ROOMOFFSET) && rno < MAXNROFROOMS + 1 {
                sq.roomno = ri[rno - usize::from(ROOMOFFSET)] + ROOMOFFSET;
            }
        }
    }
}

/// C `mkroom_cmp(x, y)`: rooms go by their left edge.
// C: mklev.c mkroom_cmp
fn mkroom_cmp(x: &Room, y: &Room) -> i32 {
    let (xlx, ylx) = (x.x1 + 1, y.x1 + 1);
    if xlx < ylx {
        return -1;
    }
    i32::from(xlx > ylx)
}

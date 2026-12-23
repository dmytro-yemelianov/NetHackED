//! What C keeps per square about rooms, and the squares of a room (mklev.c `topologize`).

use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

use crate::level::DungeonLevel;
use crate::room::{Room, MAXNROFROOMS, NO_ROOM, ROOMOFFSET, SHARED};

/// What C keeps per square about rooms (`struct rm`: `roomno` rm.h:168, `edge` :169, `horizontal`
/// :164). The grid is sparse: a square with none of these is the default. A door's `doormask`
/// (rm.h:213, C's `flags`) is its `Tile`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SqRoom {
    /// `roomno`: [`NO_ROOM`], [`SHARED`], `SHARED_PLUS` or the room's index plus [`ROOMOFFSET`].
    pub roomno: u8,
    /// `edge`: a boundary of a special room.
    pub edge: bool,
    /// `horizontal`: the wall or door is horizontal.
    pub horizontal: bool,
    /// `wall_info & W_NONDIGGABLE`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nondiggable: bool,
    /// `wall_info & W_NONPASSWALL`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nonpasswall: bool,
    /// `candig`: ground that may be dug where the level forbids it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub candig: bool,
    /// `seenv`: from which angles the square has been seen (`SV0` to `SV7`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub seenv: u8,
    /// `wall_info & WM_MASK`: which symbol a wall shows.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wall_mode: u8,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

/// C `WM_MASK`, `W_NONDIGGABLE` and `W_NONPASSWALL` (rm.h:300): the bits of `wall_info`.
pub const WM_MASK: u8 = 0x07;
pub const W_NONDIGGABLE: u8 = 0x08;
pub const W_NONPASSWALL: u8 = 0x10;

impl DungeonLevel {
    /// What C keeps about rooms at a square (`levl[x][y]`): the default where nothing is set.
    pub fn sq(&self, c: Coord) -> SqRoom {
        self.sq.get(&c).copied().unwrap_or_default()
    }

    /// C `levl[x][y].roomno`.
    pub fn roomno(&self, c: Coord) -> u8 {
        self.sq(c).roomno
    }

    fn sq_mut(&mut self, c: Coord) -> &mut SqRoom {
        self.sq.entry(c).or_default()
    }

    /// C `levl[x][y].seenv`.
    pub fn seenv(&self, c: Coord) -> u8 {
        self.sq(c).seenv
    }

    /// C `levl[x][y].seenv = seenv`.
    pub fn set_seenv(&mut self, c: Coord, seenv: u8) {
        if self.seenv(c) != seenv {
            self.sq_mut(c).seenv = seenv;
        }
    }

    /// C `levl[x][y].wall_info`. A door's mask, which C keeps in the same bits, is its `Tile`.
    // C: rm.h wall_info
    pub fn wall_info(&self, c: Coord) -> u8 {
        let sq = self.sq(c);
        let dig = if sq.nondiggable { W_NONDIGGABLE } else { 0 };
        let pass = if sq.nonpasswall { W_NONPASSWALL } else { 0 };
        sq.wall_mode | dig | pass
    }

    /// C `levl[x][y].wall_info = info`.
    // C: rm.h wall_info
    pub fn set_wall_info(&mut self, c: Coord, info: u8) {
        if self.wall_info(c) != info {
            let sq = self.sq_mut(c);
            sq.wall_mode = info & WM_MASK;
            sq.nondiggable = info & W_NONDIGGABLE != 0;
            sq.nonpasswall = info & W_NONPASSWALL != 0;
        }
    }

    /// C `svr.rooms[idx]`: a room of the level, or past `MAXNROFROOMS` one of `gs.subrooms`
    /// (C keeps them in one array).
    pub fn room(&self, idx: usize) -> Option<&Room> {
        match idx.checked_sub(MAXNROFROOMS + 1) {
            Some(k) => self.subrooms.get(k),
            None => self.rooms.get(idx),
        }
    }

    /// [`Self::room`] to write.
    pub fn room_mut(&mut self, idx: usize) -> Option<&mut Room> {
        match idx.checked_sub(MAXNROFROOMS + 1) {
            Some(k) => self.subrooms.get_mut(k),
            None => self.rooms.get_mut(idx),
        }
    }

    /// C `topologize` (mklev.c:1597) of room `idx`: the room's squares know their room. The
    /// engine's `Rect` holds the walls, so C's `lx, ly, hx, hy` are one inside it.
    // C: mklev.c topologize
    pub fn topologize(&mut self, idx: usize) {
        let Some(room) = self.room(idx).copied() else {
            return;
        };
        let roomno = idx as u8 + ROOMOFFSET;
        let (lowx, lowy, hix, hiy) = (room.x1 + 1, room.y1 + 1, room.x2 - 1, room.y2 - 1);
        if hix < lowx || hiy < lowy {
            return;
        }
        if self.roomno(Coord::new_unchecked(lowx, lowy)) == roomno || room.irregular {
            return;
        }
        for x in lowx..=hix {
            for y in lowy..=hiy {
                self.sq_mut(Coord::new_unchecked(x, y)).roomno = roomno;
            }
        }
        let edge = |level: &mut Self, x: usize, y: usize| {
            let sq = level.sq_mut(Coord::new_unchecked(x, y));
            sq.edge = true;
            sq.roomno = if sq.roomno != NO_ROOM { SHARED } else { roomno };
        };
        for x in lowx - 1..=hix + 1 {
            for y in [lowy - 1, hiy + 1] {
                edge(self, x, y);
            }
        }
        for x in [lowx - 1, hix + 1] {
            for y in lowy..=hiy {
                edge(self, x, y);
            }
        }
        for &sub in &room.sbrooms[..room.nsubrooms.max(0) as usize] {
            self.topologize(MAXNROFROOMS + 1 + sub as usize);
        }
    }

    /// `topologize` of every room, in order (what `makelevel` does as it makes them).
    /// Replace the rooms and give each square its room (C `makerooms` then `topologize`).
    pub fn set_rooms(&mut self, rooms: Vec<Room>) {
        self.rooms = rooms;
        self.topologize_all();
    }

    pub fn topologize_all(&mut self) {
        for idx in 0..self.rooms.len() {
            self.topologize(idx);
        }
    }
}

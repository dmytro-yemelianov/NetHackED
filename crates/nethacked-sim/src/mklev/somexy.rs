//! C `mkroom.c`'s squares of a room by chance: `somex`, `somey`, `somexy` and `somexyspace`.

use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_dungeon::Room;
use nethacked_types::{Coord, Tile};

use crate::world::SimulationWorld;

/// C's `lx`, `hx`, `ly`, `hy` of a room: its floor, without the walls the engine's has.
fn floor(room: &Room) -> (i32, i32, i32, i32) {
    let (x1, x2) = (room.x1 as i32, room.x2 as i32);
    (x1 + 1, x2 - 1, room.y1 as i32 + 1, room.y2 as i32 - 1)
}

impl SimulationWorld {
    /// C `somex(croom)`: a column of the room's floor.
    // C: mkroom.c somex
    pub(crate) fn somex(&mut self, room: &Room) -> i32 {
        let (lx, hx, _, _) = floor(room);
        self.rn1((hx - lx + 1) as u32, lx)
    }

    /// C `somey(croom)`: a row of the room's floor.
    // C: mkroom.c somey
    pub(crate) fn somey(&mut self, room: &Room) -> i32 {
        let (_, _, ly, hy) = floor(room);
        self.rn1((hy - ly + 1) as u32, ly)
    }

    /// C `somexy(croom, &c)`: a square of room `croom` by chance (with C's index: a room, or
    /// a subroom past `MAXNROFROOMS`), not in one of its subrooms.
    // C: mkroom.c somexy
    pub fn somexy(&mut self, croom: usize) -> Option<Coord> {
        let room = self.svr_room(croom).copied()?;
        self.somexy_room(&room)
    }

    /// [`Self::somexy`] of a room the caller holds.
    // C: mkroom.c somexy
    fn somexy_room(&mut self, room: &Room) -> Option<Coord> {
        let (mut x, mut y) = (0, 0);
        self.somexy_at(room, &mut x, &mut y)
            .then(|| Coord::new_unchecked(x as usize, y as usize))
    }

    /// C `somexy` with its `c`, which keeps the last square tried when it fails.
    // C: mkroom.c somexy
    pub(crate) fn somexy_at(&mut self, room: &Room, x: &mut i32, y: &mut i32) -> bool {
        if room.irregular {
            let i = self.room_index(room) as i32 + i32::from(ROOMOFFSET);
            let of_room = |w: &Self, x: i32, y: i32| {
                let sq = w.level.sq(Coord::new_unchecked(x as usize, y as usize));
                !sq.edge && i32::from(sq.roomno) == i
            };
            for _ in 0..100 {
                (*x, *y) = (self.somex(room), self.somey(room));
                if of_room(self, *x, *y) {
                    return true;
                }
            }
            let (lx, hx, ly, hy) = floor(room);
            let found = (lx..=hx).flat_map(|cx| (ly..=hy).map(move |cy| (cx, cy)));
            let first = found.into_iter().find(|&(cx, cy)| of_room(self, cx, cy));
            return first.is_some_and(|c| {
                (*x, *y) = c;
                true
            });
        }
        if room.nsubrooms == 0 {
            (*x, *y) = (self.somex(room), self.somey(room));
            return true;
        }
        self.somexy_beside_subrooms(room, x, y)
    }

    /// C `croom - svr.rooms`: where the room is among the level's. `sort_rooms` moves the
    /// rooms and leaves each its old `roomnoidx`.
    fn room_index(&self, room: &Room) -> usize {
        let mut rooms = self.level.rooms.iter();
        let at = rooms.position(|r| r.roomnoidx == room.roomnoidx);
        at.unwrap_or(room.roomnoidx as usize)
    }

    /// `somexy` in a room with subrooms: a square that is no wall and in none of them.
    // C: mkroom.c somexy
    fn somexy_beside_subrooms(&mut self, room: &Room, x: &mut i32, y: &mut i32) -> bool {
        let subrooms: Vec<usize> = room.sbrooms[..room.nsubrooms as usize]
            .iter()
            .map(|&i| i as usize)
            .collect();
        for _ in 0..100 {
            (*x, *y) = (self.somex(room), self.somey(room));
            let c = Coord::new_unchecked(*x as usize, *y as usize);
            if matches!(
                self.level.get_tile(c),
                Tile::Wall { .. } | Tile::DrawbridgeWall
            ) {
                continue;
            }
            if subrooms.iter().any(|&s| self.inside_room(s, c)) {
                continue;
            }
            return true;
        }
        false
    }

    /// C `somexyspace(croom, &c)`: a square of the room by chance with nothing on it (no
    /// trap, furniture, water or lava) and floor, corridor or ice; `None` after 101 tries.
    // C: mkroom.c somexyspace
    pub(crate) fn somexyspace(&mut self, room: &Room) -> Option<Coord> {
        let (okay, c) = self.somexyspace_last(room);
        okay.then_some(c)
    }

    /// [`Self::somexyspace`] with its `c`: the last square tried, when none is good.
    // C: mkroom.c somexyspace
    pub(super) fn somexyspace_last(&mut self, room: &Room) -> (bool, Coord) {
        let (mut x, mut y) = (0, 0);
        let mut trycnt = 0;
        loop {
            let okay = self.somexy_at(room, &mut x, &mut y)
                && crate::monmove::isok(x, y).is_some_and(|c| {
                    let tile = self.level.get_tile(c);
                    !self.occupied(c) && (matches!(tile, Tile::Room | Tile::Corr) || tile.is_ice())
                });
            let c = Coord::new_unchecked(x.max(0) as usize, y.max(0) as usize);
            let again = trycnt < 100 && !okay;
            trycnt += 1;
            if !again {
                return (okay, c);
            }
        }
    }
}

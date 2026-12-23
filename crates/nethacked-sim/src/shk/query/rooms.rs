//! The rooms of a square (card H0): C hack.c `in_rooms` and its neighbours,
//! mkroom.c `inside_room` and `search_special`, dungeon.c `on_level`. A room
//! is C's: the number its squares hold (`roomno`) and their `edge`.

use nethacked_arena::{ActorId, DLevel};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_dungeon::room::{
    rtype::{OROOM, SHOPBASE},
    MAXNROFROOMS, NO_ROOM, ROOMOFFSET, SHARED, SHARED_PLUS,
};
use nethacked_dungeon::Room;
use nethacked_types::{Coord, Tile, COLNO, ROWNO};

use crate::world::SimulationWorld;

/// C `ANY_TYPE` (mkroom.h:84): `search_special` of any special room.
pub const ANY_TYPE: i8 = -1;
/// C `ANY_SHOP` (mkroom.h:85): `search_special` of any shop.
pub const ANY_SHOP: i8 = -2;

/// C `on_level(lev1, lev2)`: the two are the same level.
// C: dungeon.c on_level
pub fn on_level(lev1: &DLevel, lev2: &DLevel) -> bool {
    lev1.dnum == lev2.dnum && lev1.dlevel == lev2.dlevel
}

/// C `strchr(s, c)` of a room string: `c` is in it. As C's, it finds the
/// end of the string for 0.
pub(crate) fn has_room(rooms: &[u8], c: u8) -> bool {
    c == 0 || rooms.contains(&c)
}

/// The rooms of a `[u8; 5]` of C's `u` (`u.urooms`, `u.ushops`, ...), up to its 0.
pub(crate) fn cstr(s: &[u8; 5]) -> &[u8] {
    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    &s[..end]
}

/// `rooms` as a `[u8; 5]` of C's `u`, ended by 0 (C `Strcpy`).
fn to_cstr(rooms: &[u8]) -> [u8; 5] {
    let mut s = [0; 5];
    for (d, c) in s.iter_mut().zip(rooms.iter().take(4)) {
        *d = *c;
    }
    s
}

impl SimulationWorld {
    /// `u.urooms` of a hero whom the oracle's loader put on her square.
    #[cfg(feature = "oracle")]
    pub(crate) fn hero_stands_in_rooms(&mut self) {
        self.hero_rooms.urooms = to_cstr(&self.in_rooms(self.hero_coord(), 0));
    }

    /// C `svr.rooms[idx]`: a room of the level, or past `MAXNROFROOMS` one of
    /// `gs.subrooms` (C keeps them in the same array).
    pub(crate) fn svr_room(&self, idx: usize) -> Option<&Room> {
        if idx <= MAXNROFROOMS {
            self.level.rooms.get(idx)
        } else {
            self.mklev_globals.subrooms.get(idx - MAXNROFROOMS - 1)
        }
    }

    /// [`Self::svr_room`] to write (C `svr.rooms[idx].resident = ...`).
    pub(crate) fn svr_room_mut(&mut self, idx: usize) -> Option<&mut Room> {
        if idx <= MAXNROFROOMS {
            self.level.rooms.get_mut(idx)
        } else {
            self.mklev_globals.subrooms.get_mut(idx - MAXNROFROOMS - 1)
        }
    }

    /// C `IS_SHOP(x)` (hack.c:55): room `idx` is a shop.
    pub(crate) fn is_shop_room(&self, idx: usize) -> bool {
        self.svr_room(idx).is_some_and(|r| r.rtype >= SHOPBASE)
    }

    /// C `in_rooms(x, y, typewanted)`: the rooms of `c` as C's string, the
    /// last found first, so that `[0]` is C's `*in_rooms(...)`. A square of
    /// one room gives it; a shared wall or door gives the rooms of the
    /// squares around it. `typewanted` 0 is any room, `SHOPBASE` any shop.
    // C: hack.c in_rooms
    pub fn in_rooms(&self, c: Coord, typewanted: i8) -> Vec<u8> {
        let goodtype = |rno: u8| {
            typewanted == 0
                || self
                    .svr_room(usize::from(rno - ROOMOFFSET))
                    .is_some_and(|r| {
                        r.rtype == typewanted || (typewanted == SHOPBASE && r.rtype > SHOPBASE)
                    })
        };
        let mut found: Vec<u8> = Vec::new();
        let step = match self.level.roomno(c) {
            NO_ROOM => return found,
            SHARED => 2,
            SHARED_PLUS => 1,
            rno => {
                // i.e. a regular room #
                if goodtype(rno) {
                    found.push(rno);
                }
                return found;
            }
        };
        let (x, y) = (c.x as i64, c.y as i64);
        let (mut min_x, mut max_x) = (x - 1, x + 1);
        if x < 1 {
            min_x += step;
        } else if x >= COLNO as i64 {
            max_x -= step;
        }
        let mut min_y = y - 1;
        let mut max_y_offset = 2;
        if min_y < 0 {
            min_y += step;
            max_y_offset -= step;
        } else if min_y + max_y_offset >= ROWNO as i64 {
            max_y_offset -= step;
        }
        for x in (min_x..=max_x).step_by(step as usize) {
            for y in (0..=max_y_offset).step_by(step as usize) {
                let at = Coord::new_unchecked(x as usize, (min_y + y) as usize);
                let rno = self.level.roomno(at);
                if rno >= ROOMOFFSET && !found.contains(&rno) && goodtype(rno) {
                    found.insert(0, rno);
                }
            }
        }
        found
    }

    /// C `in_town(x, y)`: `c` is in a town: in a room with subrooms, or
    /// anywhere on a town level that has none.
    // C: hack.c in_town
    pub fn in_town(&self, c: Coord) -> bool {
        if !self.level.flags.has_town {
            return false;
        }
        // See if (x,y) is in a room with subrooms, if so, assume it's the
        // town.  If there are no subrooms, the whole level is in town.
        let mut has_subrooms = false;
        for (idx, sroom) in self.level.rooms.iter().enumerate() {
            if sroom.nsubrooms > 0 {
                has_subrooms = true;
                if self.inside_room(idx, c) {
                    return true;
                }
            }
        }
        !has_subrooms
    }

    /// C `monstinroom(mdat, roomno)`: the first living monster of species
    /// `mdat` in room `roomno`.
    // C: hack.c monstinroom
    pub fn monstinroom(&self, mdat: M, roomno: usize) -> Option<ActorId> {
        let rno = roomno as u8 + ROOMOFFSET;
        self.fmon().into_iter().find(|&mtmp| {
            !self.deadmonster(mtmp)
                && self.mdat(mtmp).and_then(|d| d.id) == Some(mdat)
                && self
                    .in_rooms(self.arena.actors[mtmp].coord, 0)
                    .contains(&rno)
        })
    }

    /// C `furniture_present(furniture, roomno)`: room `roomno` holds a square
    /// of `furniture`'s type (C `levl[x][y].typ`).
    // C: hack.c furniture_present
    pub fn furniture_present(&self, furniture: &Tile, roomno: usize) -> bool {
        let Some(sroom) = self.svr_room(roomno) else {
            return false;
        };
        let typ = std::mem::discriminant(furniture);
        // the inside_room() check handles irregularly shaped rooms
        for y in sroom.y1 + 1..sroom.y2 {
            for x in sroom.x1 + 1..sroom.x2 {
                let at = Coord::new_unchecked(x, y);
                let here = std::mem::discriminant(self.level.get_tile(at));
                if here == typ && self.inside_room(roomno, at) {
                    return true;
                }
            }
        }
        false
    }

    /// C `move_update(newlev)`: the hero's rooms and shops, those she has
    /// just entered and the shops she has just left.
    // C: hack.c move_update
    pub fn move_update(&mut self, newlev: bool) {
        let hr = &mut self.hero_rooms;
        hr.urooms0 = hr.urooms;
        hr.ushops0 = hr.ushops;
        if newlev {
            hr.urooms = [0; 5];
            hr.uentered = [0; 5];
            hr.ushops = [0; 5];
            hr.ushops_entered = [0; 5];
            hr.ushops_left = hr.ushops0;
            return;
        }
        let urooms = self.in_rooms(self.hero_coord(), 0);
        let (urooms0, ushops0) = (self.hero_rooms.urooms0, self.hero_rooms.ushops0);
        let (mut entered, mut shops, mut shops_entered) = (Vec::new(), Vec::new(), Vec::new());
        for &c in &urooms {
            if !has_room(cstr(&urooms0), c) {
                entered.push(c);
            }
            if self.is_shop_room(usize::from(c - ROOMOFFSET)) {
                shops.push(c);
                if !has_room(cstr(&ushops0), c) {
                    shops_entered.push(c);
                }
            }
        }
        // filter u.ushops0 -> u.ushops_left
        let left: Vec<u8> = cstr(&ushops0)
            .iter()
            .copied()
            .filter(|&c| !has_room(&shops, c))
            .collect();
        let hr = &mut self.hero_rooms;
        hr.urooms = to_cstr(&urooms);
        hr.uentered = to_cstr(&entered);
        hr.ushops = to_cstr(&shops);
        hr.ushops_entered = to_cstr(&shops_entered);
        hr.ushops_left = to_cstr(&left);
    }

    /// C `inside_room(croom, x, y)`: `c` is in room `idx` or on its walls; an
    /// irregular room asks its squares.
    // C: mkroom.c inside_room
    pub fn inside_room(&self, idx: usize, c: Coord) -> bool {
        let Some(croom) = self.svr_room(idx) else {
            return false;
        };
        if croom.irregular {
            let sq = self.level.sq(c);
            return !sq.edge && usize::from(sq.roomno) == idx + usize::from(ROOMOFFSET);
        }
        // the engine's rectangle holds the walls: C's lx - 1 to hx + 1
        c.x >= croom.x1 && c.x <= croom.x2 && c.y >= croom.y1 && c.y <= croom.y2
    }

    /// C `search_special(type)`: the first room, then subroom, of `type`
    /// (`ANY_TYPE` a special one, `ANY_SHOP` a shop), as its index of
    /// C's `svr.rooms`.
    // C: mkroom.c search_special
    pub fn search_special(&self, typ: i8) -> Option<usize> {
        let wanted = |r: &Room| {
            (typ == ANY_TYPE && r.rtype != OROOM)
                || (typ == ANY_SHOP && r.rtype >= SHOPBASE)
                || r.rtype == typ
        };
        if let Some(idx) = self.level.rooms.iter().position(wanted) {
            return Some(idx);
        }
        let subrooms = &self.mklev_globals.subrooms;
        subrooms
            .iter()
            .position(wanted)
            .map(|k| MAXNROFROOMS + 1 + k)
    }
}

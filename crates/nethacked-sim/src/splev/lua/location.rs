//! C `sp_lev.c` `get_location`: the square of a level file's coordinates, or one by chance.

use nethacked_data::ItemKindId;
use nethacked_types::{Coord, COLNO, ROWNO};

use super::coord::get_unpacked_coord;
use crate::monmove::isok;
use crate::world::SimulationWorld;

pub use crate::splev::being::DRY;

/// C `WET` (sp_lev.h): water.
pub const WET: u32 = 0x2;
/// C `HOT`: lava.
pub const HOT: u32 = 0x4;
/// C `SOLID`: rock and walls.
pub const SOLID: u32 = 0x8;
/// C `ANY_LOC`: even off the level.
pub const ANY_LOC: u32 = 0x10;
/// C `NO_LOC_WARN`: -1, -1 when there is no place.
pub const NO_LOC_WARN: u32 = 0x20;
/// C `SPACELOC`: as `DRY`, but accept furniture too.
pub const SPACELOC: u32 = 0x40;

/// C `gx.x_maze_max` and `gy.y_maze_max` (mkmaze.c, decl.c).
pub const X_MAZE_MAX: i32 = (COLNO as i32 - 1) & !1;
pub const Y_MAZE_MAX: i32 = (ROWNO as i32 - 1) & !1;

/// C's `is_ok_location_func`: a caller's own test of a square.
pub type OkLocation = fn(&SimulationWorld, i32, i32) -> bool;

/// A square of `levl[][]`, column 0 with them.
pub(crate) fn square(x: i32, y: i32) -> Option<Coord> {
    let inside = (0..COLNO as i32).contains(&x) && (0..ROWNO as i32).contains(&y);
    inside.then(|| Coord::new_unchecked(x as usize, y as usize))
}

impl SimulationWorld {
    /// `ok` is what C's `set_ok_location_func` set.
    // C: sp_lev.c is_ok_location
    pub fn is_ok_location(&self, x: i32, y: i32, humidity: u32, ok: Option<OkLocation>) -> bool {
        if self.is_waterlevel() {
            return true;
        }
        if let Some(ok) = ok {
            return ok(self, x, y);
        }
        if humidity & ANY_LOC != 0 {
            return true;
        }
        let Some(c) = square(x, y) else {
            return false;
        };
        let tile = self.level.get_tile(c);
        if humidity & SOLID != 0 && tile.is_obstructed() {
            return true;
        }
        // C's SPACE_POS
        if humidity & (DRY | SPACELOC) != 0 && tile.typ() as i8 > super::mapchr::DOOR {
            let bould = self.sobj_at(ItemKindId::BOULDER, c);
            if !bould || humidity & SOLID != 0 {
                return true;
            }
        }
        (humidity & WET != 0 && tile.is_pool()) || (humidity & HOT != 0 && tile.is_lava())
    }

    /// C `get_location(&x, &y, humidity, croom)`: the coordinates are of the room `croom`
    /// (C's index of `svr.rooms`), or of the map; a negative `x` asks for a square by chance.
    /// The answer may be off the level with `ANY_LOC` and is -1, -1 for no place with
    /// `NO_LOC_WARN`.
    // C: sp_lev.c get_location
    pub fn get_location(
        &mut self,
        at: (i32, i32),
        humidity: u32,
        croom: Option<usize>,
    ) -> (i32, i32) {
        self.get_location_with(at, humidity, croom, None)
    }

    /// [`Self::get_location`] between C's `set_ok_location_func(ok)` and
    /// `set_ok_location_func(NULL)`.
    // C: sp_lev.c get_location, set_ok_location_func
    pub fn get_location_with(
        &mut self,
        at: (i32, i32),
        humidity: u32,
        croom: Option<usize>,
        ok: Option<OkLocation>,
    ) -> (i32, i32) {
        let (mx, my, sx, sy) = self.location_area(croom);
        let (x, y) = if at.0 >= 0 {
            (at.0 + mx, at.1 + my)
        } else {
            self.random_location((mx, my, sx, sy), humidity, croom, ok)
        };
        if humidity & ANY_LOC != 0 || isok(x, y).is_some() {
            (x, y)
        } else if humidity & NO_LOC_WARN == 0 {
            (X_MAZE_MAX, Y_MAZE_MAX)
        } else {
            (-1, -1)
        }
    }

    /// The first column and row, the width and the height of the room or the map.
    fn location_area(&mut self, croom: Option<usize>) -> (i32, i32, i32, i32) {
        if let Some(room) = croom.and_then(|croom| self.svr_room(croom)) {
            // C's lx..hx, ly..hy: the engine's rooms have their walls in them
            let (lx, hx) = (room.x1 as i32 + 1, room.x2 as i32 - 1);
            let (ly, hy) = (room.y1 as i32 + 1, room.y2 as i32 - 1);
            return (lx, ly, hx - lx + 1, hy - ly + 1);
        }
        let making = self.making_mut();
        (making.xstart, making.ystart, making.xsize, making.ysize)
    }

    /// `get_location`'s loop: 100 squares by chance, then every square in order.
    // C: sp_lev.c get_location
    fn random_location(
        &mut self,
        (mx, my, sx, sy): (i32, i32, i32, i32),
        humidity: u32,
        croom: Option<usize>,
        ok: Option<OkLocation>,
    ) -> (i32, i32) {
        let room = croom.and_then(|croom| self.svr_room(croom)).copied();
        let mut at = (0, 0);
        for _ in 0..100 {
            match &room {
                Some(room) => {
                    // C does not look at the result: a failed somexy's last square counts
                    self.somexy_at(room, &mut at.0, &mut at.1);
                }
                None => {
                    at.0 = mx + self.rn2(sx as u32) as i32;
                    at.1 = my + self.rn2(sy as u32) as i32;
                }
            }
            if self.is_ok_location(at.0, at.1, humidity, ok) {
                return at;
            }
        }
        let squares = (0..sx).flat_map(|xx| (0..sy).map(move |yy| (mx + xx, my + yy)));
        for (x, y) in squares {
            at = (x, y);
            if self.is_ok_location(x, y, humidity, ok) {
                return at;
            }
        }
        // not modelled: impossible("get_location:  can't find a place!"), which keeps the last
        // square (interface, M8)
        if humidity & NO_LOC_WARN != 0 {
            at = (-1, -1);
        }
        at
    }

    /// C `get_location_coord(&x, &y, humidity, croom, crd)`: `crd` is a packed coordinate
    /// (`sp_coord_pack`, `sp_coord_pack_random`).
    // C: sp_lev.c get_location_coord
    pub fn get_location_coord(
        &mut self,
        humidity: u32,
        croom: Option<usize>,
        crd: i64,
    ) -> (i32, i32) {
        self.get_location_coord_with(humidity, croom, crd, None)
    }

    /// [`Self::get_location_coord`] between C's `set_ok_location_func(ok)` and
    /// `set_ok_location_func(NULL)`.
    // C: sp_lev.c get_location_coord, set_ok_location_func
    pub fn get_location_coord_with(
        &mut self,
        humidity: u32,
        croom: Option<usize>,
        crd: i64,
        ok: Option<OkLocation>,
    ) -> (i32, i32) {
        let c = get_unpacked_coord(crd, humidity);
        let no_warn = if c.is_random { NO_LOC_WARN } else { 0 };
        let at = self.get_location_with((c.x, c.y), c.getloc_flags | no_warn, croom, ok);
        if at == (-1, -1) && c.is_random {
            return self.get_location_with(at, humidity, croom, ok);
        }
        at
    }

    /// The whole level is the map.
    // C: sp_lev.c reset_xystart_size
    pub fn reset_xystart_size(&mut self) {
        let making = self.making_mut();
        // column 0 is off limits
        (making.xstart, making.ystart) = (1, 0);
        (making.xsize, making.ysize) = (COLNO as i32 - 1, ROWNO as i32);
    }
}

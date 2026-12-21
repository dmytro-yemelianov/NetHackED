//! C `mklev.c` `makecorridors`, `join`, `finddpos`, `finddpos_shift`, `good_rm_wall_doorpos`
//! and `sp_lev.c` `dig_corridor`: the corridors between the rooms and where their doors go.

use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_types::{Coord, Direction, Tile, COLNO, ROWNO};

use super::topology::{is_any_door, is_obstructed};
use super::Scorr;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// A room's floor, C's `lx, ly, hx, hy`.
pub(super) struct Interior {
    pub(super) lx: i32,
    pub(super) ly: i32,
    pub(super) hx: i32,
    pub(super) hy: i32,
}

impl SimulationWorld {
    /// The floor of room `idx` (C `svr.rooms[idx]` or a subroom past `MAXNROFROOMS`).
    pub(super) fn interior(&self, idx: usize) -> Interior {
        let r = self.svr_room(idx).expect("a room of the level").rect;
        let (x1, y1, x2, y2) = (r.x1 as i32, r.y1 as i32, r.x2 as i32, r.y2 as i32);
        Interior {
            lx: x1 + 1,
            ly: y1 + 1,
            hx: x2 - 1,
            hy: y2 - 1,
        }
    }

    /// C `makecorridors()`: each room joined to the next, to the one after when they are
    /// apart, to any it still cannot reach, and a few corridors more that may lead nowhere.
    // C: mklev.c makecorridors
    pub fn makecorridors(&mut self, scorr: &mut Scorr, events: &mut Vec<GameEvent>) {
        let nroom = self.level.rooms.len();
        for a in 0..nroom.saturating_sub(1) {
            self.join(a, a + 1, false, scorr, events);
            if self.rn2(50) == 0 {
                break;
            }
        }
        for a in 0..nroom.saturating_sub(2) {
            if self.mklev_globals.smeq[a] != self.mklev_globals.smeq[a + 2] {
                self.join(a, a + 2, false, scorr, events);
            }
        }
        let mut any = true;
        let mut a = 0;
        while any && a < nroom {
            any = false;
            for b in 0..nroom {
                if self.mklev_globals.smeq[a] != self.mklev_globals.smeq[b] {
                    self.join(a, b, false, scorr, events);
                    any = true;
                }
            }
            a += 1;
        }
        if nroom > 2 {
            for _ in 0..self.rn2(nroom as u32) + 4 {
                let a = self.rn2(nroom as u32) as usize;
                let mut b = self.rn2(nroom as u32 - 2) as usize;
                if b >= a {
                    b += 2;
                }
                self.join(a, b, true, scorr, events);
            }
        }
    }

    /// C `join(a, b, nxcor)`: a corridor from room `a` to room `b` with a door at each end;
    /// `nxcor`, one of the extra ones, may stop short.
    // not modelled: an arboreal level's corridors of floor (M6)
    // C: mklev.c join
    fn join(
        &mut self,
        a: usize,
        b: usize,
        nxcor: bool,
        scorr: &mut Scorr,
        events: &mut Vec<GameEvent>,
    ) {
        let (croom, troom) = (self.level.rooms[a], self.level.rooms[b]);
        if !croom.needjoining || !troom.needjoining {
            return;
        }
        let (c, t) = (self.interior(a), self.interior(b));
        let (cdir, tdir) = if t.lx > c.hx {
            (Direction::East, Direction::West)
        } else if t.hy < c.ly {
            (Direction::North, Direction::South)
        } else if t.hx < c.lx {
            (Direction::West, Direction::East)
        } else {
            (Direction::South, Direction::North)
        };
        let Some((xx, yy)) = self.finddpos(cdir, a, scorr) else {
            return;
        };
        let Some(tt) = self.finddpos(tdir, b, scorr) else {
            return;
        };
        let (dx, dy) = cdir.delta();
        let (dx, dy) = (dx as i32, dy as i32);
        if nxcor && !self.is_stone(xx + dx, yy + dy, scorr) {
            return;
        }
        let dest = (tt.0 - dx, tt.1 - dy);
        let (dug, npoints) = self.dig_corridor(
            (xx + dx, yy + dy),
            dest,
            nxcor,
            &Tile::Corr,
            &Tile::Stone,
            scorr,
        );
        if npoints > 0 && (self.okdoor(xx, yy) || !nxcor) {
            self.dodoor(at(xx, yy), a, events);
        }
        if !dug {
            return;
        }
        if self.okdoor(tt.0, tt.1) || !nxcor {
            self.dodoor(at(tt.0, tt.1), b, events);
        }
        let smeq = &mut self.mklev_globals.smeq;
        if smeq[a] < smeq[b] {
            smeq[b] = smeq[a];
        } else {
            smeq[a] = smeq[b];
        }
    }

    /// C `finddpos(&cc, dir, aroom)`: a place for a door in the wall of room `aroom` that
    /// faces `dir`, by chance in twenty tries, else the first.
    // C: mklev.c finddpos
    pub(super) fn finddpos(
        &mut self,
        dir: Direction,
        aroom: usize,
        scorr: &Scorr,
    ) -> Option<(i32, i32)> {
        let r = self.interior(aroom);
        let (x1, x2, y1, y2) = match dir {
            Direction::North => (r.lx, r.hx, r.ly - 1, r.ly - 1),
            Direction::South => (r.lx, r.hx, r.hy + 1, r.hy + 1),
            Direction::West => (r.lx - 1, r.lx - 1, r.ly, r.hy),
            _ => (r.hx + 1, r.hx + 1, r.ly, r.hy),
        };
        for _ in 0..20 {
            let x = if x2 != x1 {
                self.rn1((x2 - x1 + 1) as u32, x1)
            } else {
                x1
            };
            let y = if y2 != y1 {
                self.rn1((y2 - y1 + 1) as u32, y1)
            } else {
                y1
            };
            if let Some(found) = self.finddpos_shift((x, y), dir, aroom, scorr) {
                return Some(found);
            }
        }
        let all = (x1..=x2).flat_map(|x| (y1..=y2).map(move |y| (x, y)));
        all.into_iter()
            .find_map(|xy| self.finddpos_shift(xy, dir, aroom, scorr))
    }

    /// C `finddpos_shift(&x, &y, dir, aroom)`: `x, y` takes a door into the room, or, for a
    /// room that is not rectangular, a square further in does.
    // C: mklev.c finddpos_shift
    fn finddpos_shift(
        &self,
        (x, y): (i32, i32),
        dir: Direction,
        aroom: usize,
        scorr: &Scorr,
    ) -> Option<(i32, i32)> {
        let (dx, dy) = dir.delta();
        // C's DIR_180(dir): into the room
        let inward = (-(dx as i32), -(dy as i32));
        if self.good_rm_wall_doorpos(x, y, inward, aroom) {
            return Some((x, y));
        }
        if !self.svr_room(aroom).is_some_and(|r| r.irregular) {
            return None;
        }
        let r = self.interior(aroom);
        let open = |x: i32, y: i32| {
            self.tile_xy(x, y).is_some()
                && (self.is_stone(x, y, scorr) || self.tile_xy(x, y) == Some(&Tile::Corr))
        };
        let (mut rx, mut ry) = (x, y);
        while open(rx, ry) {
            rx += inward.0;
            ry += inward.1;
            if self.good_rm_wall_doorpos(rx, ry, inward, aroom) {
                return Some((rx, ry));
            }
            if !open(rx, ry) || rx < r.lx || rx > r.hx || ry < r.ly || ry > r.hy {
                break;
            }
        }
        None
    }

    /// C `good_rm_wall_doorpos(x, y, dir, room)`: `x, y` is a wall or door of `room`, not by
    /// another door, with the room's own floor a step `inward`.
    // C: mklev.c good_rm_wall_doorpos
    fn good_rm_wall_doorpos(&self, x: i32, y: i32, inward: (i32, i32), aroom: usize) -> bool {
        let Some(tile) = self.tile_xy(x, y) else {
            return false;
        };
        if !self.svr_room(aroom).is_some_and(|r| r.needjoining) {
            return false;
        }
        if !(self.is_hv_wall(x, y) || is_any_door(tile)) || self.bydoor(x, y) {
            return false;
        }
        let (tx, ty) = (x + inward.0, y + inward.1);
        match self.tile_xy(tx, ty) {
            Some(t) if !is_obstructed(t) => {
                usize::from(self.level.roomno(at(tx, ty))) == aroom + usize::from(ROOMOFFSET)
            }
            _ => false,
        }
    }

    /// C `dig_corridor(org, dest, &npoints, nxcor, ftyp, btyp)`: `ftyp` through `btyp` from
    /// `org` to `dest`, now and then a secret corridor, and in an extra corridor a boulder;
    /// whether it got there, and how many squares it dug.
    // C: sp_lev.c dig_corridor
    pub(crate) fn dig_corridor(
        &mut self,
        org: (i32, i32),
        (tx, ty): (i32, i32),
        nxcor: bool,
        ftyp: &Tile,
        btyp: &Tile,
        scorr: &mut Scorr,
    ) -> (bool, i32) {
        let (cols, rows) = (COLNO as i32, ROWNO as i32);
        let (mut xx, mut yy) = org;
        if xx <= 0
            || yy <= 0
            || tx <= 0
            || ty <= 0
            || xx > cols - 1
            || tx > cols - 1
            || yy > rows - 1
            || ty > rows - 1
        {
            return (false, 0);
        }
        let (mut dx, mut dy) = if tx > xx {
            (1, 0)
        } else if ty > yy {
            (0, 1)
        } else if tx < xx {
            (-1, 0)
        } else {
            (0, -1)
        };
        xx -= dx;
        yy -= dy;
        let (mut cct, mut npoints) = (0, 0);
        while xx != tx || yy != ty {
            if cct > 500 || (nxcor && self.rn2(35) == 0) {
                return (false, npoints);
            }
            cct += 1;
            xx += dx;
            yy += dy;
            if xx >= cols - 1 || xx <= 0 || yy <= 0 || yy >= rows - 1 {
                return (false, npoints);
            }
            if self.typ_is(xx, yy, btyp, scorr) {
                npoints += 1;
                self.dig_square(at(xx, yy), nxcor, ftyp, scorr);
            } else if !self.typ_is(xx, yy, ftyp, scorr) && !scorr.contains(&at(xx, yy)) {
                return (false, npoints);
            }
            (dx, dy) = self.corridor_turn((xx, yy), (tx, ty), (dx, dy), (ftyp, btyp), scorr);
        }
        (true, npoints)
    }

    /// `dig_corridor`'s square: a secret corridor now and then, else `ftyp` and, in an extra
    /// corridor, one time in fifty a boulder.
    // C: sp_lev.c dig_corridor
    fn dig_square(&mut self, at: Coord, nxcor: bool, ftyp: &Tile, scorr: &mut Scorr) {
        if *ftyp == Tile::Corr && self.maybe_sdoor(100) {
            self.level.set_tile(at, Tile::Stone);
            scorr.insert(at);
            return;
        }
        self.level.set_tile(at, ftyp.clone());
        if nxcor && self.rn2(50) == 0 {
            self.mksobj_at(K::BOULDER, at, true, false);
        }
    }

    /// `dig_corridor`'s next step from `xx, yy`: sideways toward `tx, ty` when that is more
    /// the way, on when it can, else across, else back.
    // C: sp_lev.c dig_corridor
    fn corridor_turn(
        &mut self,
        (xx, yy): (i32, i32),
        (tx, ty): (i32, i32),
        (mut dx, mut dy): (i32, i32),
        (ftyp, btyp): (&Tile, &Tile),
        scorr: &Scorr,
    ) -> (i32, i32) {
        let (mut dix, mut diy) = ((xx - tx).abs(), (yy - ty).abs());
        if dix > diy && diy != 0 && self.rn2_i(dix - diy + 1) == 0 {
            dix = 0;
        } else if diy > dix && dix != 0 && self.rn2_i(diy - dix + 1) == 0 {
            diy = 0;
        }
        let open = |w: &Self, x: i32, y: i32| {
            w.typ_is(x, y, btyp, scorr) || w.typ_is(x, y, ftyp, scorr) || scorr.contains(&at(x, y))
        };
        if dy != 0 && dix > diy {
            let ddx = if xx > tx { -1 } else { 1 };
            if open(self, xx + ddx, yy) {
                return (ddx, 0);
            }
        } else if dx != 0 && diy > dix {
            let ddy = if yy > ty { -1 } else { 1 };
            if open(self, xx, yy + ddy) {
                return (0, ddy);
            }
        }
        if open(self, xx + dx, yy + dy) {
            return (dx, dy);
        }
        if dx != 0 {
            (dx, dy) = (0, if ty < yy { -1 } else { 1 });
        } else {
            (dx, dy) = (if tx < xx { -1 } else { 1 }, 0);
        }
        if open(self, xx + dx, yy + dy) {
            return (dx, dy);
        }
        (-dx, -dy)
    }

    /// C `levl[x][y].typ == typ` for the `Tile` of a C `typ`: stone is not a secret corridor.
    fn typ_is(&self, x: i32, y: i32, typ: &Tile, scorr: &Scorr) -> bool {
        if *typ == Tile::Stone {
            return self.is_stone(x, y, scorr);
        }
        self.tile_xy(x, y) == Some(typ)
    }
}

/// The `Coord` of C's `x, y` on the map.
pub(super) fn at(x: i32, y: i32) -> Coord {
    Coord::new_unchecked(x as usize, y as usize)
}

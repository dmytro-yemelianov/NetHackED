//! C `sp_lev.c`: what is done to the whole map when a level file has run, and to a part of it.

use nethacked_data::ItemKindId as K;
use nethacked_dungeon::{WM_MASK, W_NONDIGGABLE, W_NONPASSWALL};
use nethacked_types::{Coord, Tile, COLNO, ROWNO};

use super::SpRegion;
use crate::splev::lua::location::{X_MAZE_MAX, Y_MAZE_MAX};
use crate::splev::lua::mapchr::{tile_of_typ, CROSSWALL};
use crate::terrain::SetLit;
use crate::trap::undestroyable_trap;
use crate::world::SimulationWorld;

/// Every square of `levl[][]`, a column after the other.
pub(super) fn columns() -> impl Iterator<Item = Coord> {
    (0..COLNO).flat_map(|x| (0..ROWNO).map(move |y| Coord::new_unchecked(x, y)))
}

fn at(x: i32, y: i32) -> Coord {
    Coord::new_unchecked(x as usize, y as usize)
}

impl SimulationWorld {
    /// `SpLev_Map[x][y]`: whether the file's map set the square.
    pub(super) fn splev_map_at(&mut self, c: Coord) -> bool {
        self.making_mut().splev_map[c.x][c.y]
    }

    /// The rock and walls the file's map did not set cannot be dug or passed.
    // C: sp_lev.c solidify_map
    pub fn solidify_map(&mut self) {
        for c in columns() {
            if self.level.get_tile(c).is_stwall() && !self.splev_map_at(c) {
                let info = self.level.wall_info(c);
                self.level
                    .set_wall_info(c, info | W_NONDIGGABLE | W_NONPASSWALL);
            }
        }
    }

    /// No boulder, trap or engraving stays on water or lava.
    // C: sp_lev.c map_cleanup
    pub fn map_cleanup(&mut self) {
        for c in columns() {
            // C's IS_LAVA and IS_POOL: a raised drawbridge is a pool, whatever it spans
            if !(16..=21).contains(&self.level.get_tile(c).typ()) {
                continue;
            }
            while let Some(otmp) = self.sobj_here(K::BOULDER, c) {
                self.obj_extract_self(otmp);
                self.obfree(otmp);
            }
            if (self.trap_at(c)).is_some_and(|ttyp| !undestroyable_trap(ttyp)) {
                self.with_events(|world, events| world.deltrap(c, events));
            }
            if self.engr_at(c).is_some() {
                self.with_events(|world, events| world.del_engr(c, events));
            }
        }
    }

    // C: sp_lev.c lvlfill_swamp
    pub fn lvlfill_swamp(&mut self, fg: i8, bg: i8, lit: i8) {
        self.lvlfill_solid(bg, lit.into());
        // C's set_levltyp refuses what is no type of a square
        let fill = tile_of_typ(fg);
        let fill_at = |world: &mut Self, c: Coord| {
            if let Some(tile) = fill.clone() {
                world.set_levltyp_lit(c, tile, SetLit::To(lit & 1 != 0));
            }
        };
        // "relaxed blockwise maze" algorithm, Jamis Buck
        for x in (2..=X_MAZE_MAX.min(COLNO as i32 - 2)).step_by(2) {
            for y in (0..=Y_MAZE_MAX.min(ROWNO as i32 - 2)).step_by(2) {
                fill_at(self, at(x, y));
                let next = [at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
                let is_bg = |c: &Coord| self.level.get_tile(*c).typ() as i8 == bg;
                if next.iter().all(is_bg) {
                    let one = self.rn2(3) as usize;
                    fill_at(self, next[one]);
                }
            }
        }
    }

    /// The cross walls of the file's map were invisible bounds of its regions: now they are
    /// floor.
    // C: sp_lev.c remove_boundary_syms
    pub fn remove_boundary_syms(&mut self) {
        let is_bound = |world: &Self, c: Coord| world.level.get_tile(c).typ() as i8 == CROSSWALL;
        let has_bounds = columns()
            .filter(|c| c.x < COLNO - 1 && c.y < ROWNO - 1)
            .any(|c| is_bound(self, c));
        if !has_bounds {
            return;
        }
        let inside = |c: &Coord| c.x < X_MAZE_MAX as usize && c.y < Y_MAZE_MAX as usize;
        for c in columns().filter(inside) {
            if is_bound(self, c) && self.splev_map_at(c) {
                self.level.set_tile(c, Tile::Room);
            }
        }
    }

    /// The light of a region that will not become a room; a lit one takes in its walls.
    // C: sp_lev.c light_region
    pub fn light_region(&mut self, tmpregion: &SpRegion) {
        let litstate = tmpregion.rlit != 0;
        let (mut lowx, mut lowy) = (tmpregion.x1, tmpregion.y1);
        let (mut hix, mut hiy) = (tmpregion.x2, tmpregion.y2);
        if litstate {
            // adjust region size for walls, but only if lighted
            (lowx, hix) = ((lowx - 1).max(1), (hix + 1).min(COLNO as i32 - 1));
            (lowy, hiy) = ((lowy - 1).max(0), (hiy + 1).min(ROWNO as i32 - 1));
        }
        // C writes past the map for a region that is off it
        for x in lowx.max(0)..=hix.min(COLNO as i32 - 1) {
            for y in lowy.max(0)..=hiy.min(ROWNO as i32 - 1) {
                let lava = matches!(self.level.get_tile(at(x, y)), Tile::Lava | Tile::LavaWall);
                self.level.set_lit(at(x, y), lava || litstate);
            }
        }
    }

    /// The rock next to floor becomes walls.
    // C: sp_lev.c wallify_map
    pub fn wallify_map(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        let (y1, x1) = (y1.max(0), x1.max(1));
        let (y2, x2) = (y2.min(ROWNO as i32 - 1), x2.min(COLNO as i32 - 1));
        for y in y1..=y2 {
            let (lo_yy, hi_yy) = ((y - 1).max(0), (y + 1).min(y2));
            for x in x1..=x2 {
                if *self.level.get_tile(at(x, y)) != Tile::Stone {
                    continue;
                }
                let (lo_xx, hi_xx) = ((x - 1).max(1), (x + 1).min(x2));
                let is_floor = |xx: i32, yy: i32| {
                    let tile = self.level.get_tile(at(xx, yy));
                    tile.is_room() || tile.typ() as i8 == CROSSWALL
                };
                // the first row with floor in it tells which wall
                let row = (lo_yy..=hi_yy).find(|&yy| (lo_xx..=hi_xx).any(|xx| is_floor(xx, yy)));
                if let Some(yy) = row {
                    let wall = if yy != y { Tile::HWALL } else { Tile::VWALL };
                    self.level.set_tile(at(x, y), wall);
                }
            }
        }
    }

    /// C `levl[x][y].typ = SDOOR` of a wall. The door's mask is C's `wall_info`: a wall that
    /// cannot be dug makes a locked door, one that cannot be passed a trapped one (rm.h
    /// `D_LOCKED`, `D_TRAPPED`).
    // C: rm.h doormask, wall_info
    pub(super) fn wall_to_sdoor(&mut self, c: Coord) {
        let info = self.level.wall_info(c);
        let door = Tile::SecretDoor {
            locked: info & W_NONDIGGABLE != 0,
            trapped: info & W_NONPASSWALL != 0,
        };
        self.level.set_wall_info(c, info & WM_MASK);
        self.level.set_tile(c, door);
    }
}

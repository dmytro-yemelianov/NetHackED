//! C `selvar.c` and `nhlsel.c`: selections of squares.

use nethacked_types::{COLNO, ROWNO};

use crate::world::NhRect;

pub mod lua;
mod lua_ops;
mod lua_shape;
mod shape;
mod vars;

pub use shape::SelGradient;
pub use vars::{FloodChk, W_ANY, W_EAST, W_NORTH, W_RANDOM, W_SOUTH, W_WEST};

/// C `struct selectionvar` (hack.h): a set of squares. An empty one is
/// [`Selection::selection_new`]; the default is C's zeroed struct, which holds no map.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub wid: i32,
    pub hei: i32,
    pub bounds_dirty: bool,
    /// Use `selection_getbounds`.
    pub bounds: NhRect,
    /// `map`, a byte a square, the rows one after another; 1 more than the square's value.
    pub map: Vec<u8>,
}

/// C's bounds of a selection without squares.
const NO_BOUNDS: NhRect = NhRect {
    lx: COLNO as i16,
    ly: ROWNO as i16,
    hx: 0,
    hy: 0,
};

/// The whole level.
const ALL_BOUNDS: NhRect = NhRect {
    lx: 0,
    ly: 0,
    hx: COLNO as i16 - 1,
    hy: ROWNO as i16 - 1,
};

impl Selection {
    /// A selection without squares.
    // C: selvar.c selection_new
    pub fn selection_new() -> Selection {
        Selection {
            wid: COLNO as i32,
            hei: ROWNO as i32,
            bounds_dirty: false,
            bounds: NO_BOUNDS,
            map: vec![1; COLNO * ROWNO],
        }
    }

    /// Sets every square to `val`.
    // C: selvar.c selection_clear
    pub fn selection_clear(&mut self, val: i32) {
        self.map.fill((1 + val) as u8);
        self.bounds = if val != 0 { ALL_BOUNDS } else { NO_BOUNDS };
        self.bounds_dirty = false;
    }

    // C: selvar.c selection_clone
    pub fn selection_clone(&self) -> Selection {
        self.clone()
    }

    /// The place of a square in `map`; none off the map. C's coordinates are `coordxy`.
    fn at(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (i32::from(x as i16), i32::from(y as i16));
        let inside = (0..self.wid).contains(&x) && (0..self.hei).contains(&y);
        inside.then(|| (self.wid * y + x) as usize)
    }

    /// The square's value, 0 off the map.
    // C: selvar.c selection_getpoint
    pub fn selection_getpoint(&self, x: i32, y: i32) -> i32 {
        self.at(x, y)
            .map_or(0, |i| i32::from(self.map[i] as i8) - 1)
    }

    /// Off the map it does nothing.
    // C: selvar.c selection_setpoint
    pub fn selection_setpoint(&mut self, x: i32, y: i32, c: i32) {
        let Some(i) = self.at(x, y) else {
            return;
        };
        if c != 0 && !self.bounds_dirty {
            let (x, y, b) = (x as i16, y as i16, &mut self.bounds);
            (b.lx, b.ly) = (b.lx.min(x), b.ly.min(y));
            (b.hx, b.hy) = (b.hx.max(x), b.hy.max(y));
        } else if self.map[i] != 0 {
            // C means a square that was set, but its map holds 1 for one that is not: any 0
            // makes the bounds dirty, and they then stay behind the squares set after it
            self.bounds_dirty = true;
        }
        self.map[i] = (c + 1) as u8;
    }

    /// The bounds of the squares, the whole level when there are none.
    // C: selvar.c selection_getbounds
    pub fn selection_getbounds(&mut self, b: &mut NhRect) {
        self.selection_recalc_bounds();
        *b = self.or_all(self.bounds);
    }

    /// `selection_getbounds` for a caller that does not keep them.
    fn clean_bounds(&self) -> NhRect {
        self.or_all(if self.bounds_dirty {
            self.found_bounds()
        } else {
            self.bounds
        })
    }

    fn or_all(&self, bounds: NhRect) -> NhRect {
        if i32::from(bounds.lx) >= self.wid {
            ALL_BOUNDS
        } else {
            bounds
        }
    }

    // C: selvar.c selection_recalc_bounds
    pub fn selection_recalc_bounds(&mut self) {
        if self.bounds_dirty {
            self.bounds = self.found_bounds();
            self.bounds_dirty = false;
        }
    }

    /// The least rectangle with every square that is set.
    // C: selvar.c selection_recalc_bounds
    fn found_bounds(&self) -> NhRect {
        let mut r = NO_BOUNDS;
        let squares = (0..self.hei).flat_map(|y| (0..self.wid).map(move |x| (x, y)));
        for (x, y) in squares.filter(|&(x, y)| self.selection_getpoint(x, y) != 0) {
            let (x, y) = (x as i16, y as i16);
            (r.lx, r.ly) = (r.lx.min(x), r.ly.min(y));
            (r.hx, r.hy) = (r.hx.max(x), r.hy.max(y));
        }
        r
    }

    /// The squares that are set, in the order most of C's loops take: column by column.
    fn by_columns(&self) -> Vec<(i32, i32)> {
        let rect = squares_of(self.clean_bounds());
        rect.filter(|&(x, y)| self.selection_getpoint(x, y) != 0)
            .collect()
    }
}

/// The squares of a rectangle, column by column.
fn squares_of(rect: NhRect) -> impl Iterator<Item = (i32, i32)> {
    let (lx, hx) = (i32::from(rect.lx), i32::from(rect.hx));
    let (ly, hy) = (i32::from(rect.ly), i32::from(rect.hy));
    (lx..=hx).flat_map(move |x| (ly..=hy).map(move |y| (x, y)))
}

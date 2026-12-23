//! C `selvar.c`: a new selection and its points, which no card ports. Card E1's own versions
//! take the place of these when its lane is merged.

use nethacked_types::{COLNO, ROWNO};

use crate::splev::selection::Selection;
use crate::world::NhRect;

impl Selection {
    /// An empty selection of the whole level.
    // C: selvar.c selection_new
    pub fn selection_new() -> Selection {
        Selection {
            wid: COLNO as i32,
            hei: ROWNO as i32,
            bounds_dirty: false,
            bounds: NhRect {
                lx: COLNO as i16,
                ly: ROWNO as i16,
                hx: 0,
                hy: 0,
            },
            map: vec![1; COLNO * ROWNO],
        }
    }

    /// The place of a square in `map`.
    fn point(&self, x: i32, y: i32) -> Option<usize> {
        let inside = (0..self.wid).contains(&x) && (0..self.hei).contains(&y);
        let at = inside.then_some((self.wid * y + x) as usize);
        at.filter(|&at| at < self.map.len())
    }

    // C: selvar.c selection_getpoint
    pub fn selection_getpoint(&self, x: i32, y: i32) -> i32 {
        self.point(x, y).map_or(0, |at| i32::from(self.map[at]) - 1)
    }

    // C: selvar.c selection_setpoint
    pub fn selection_setpoint(&mut self, x: i32, y: i32, c: i32) {
        let Some(at) = self.point(x, y) else {
            return;
        };
        if c != 0 && !self.bounds_dirty {
            let (b, x, y) = (&mut self.bounds, x as i16, y as i16);
            (b.lx, b.ly) = (b.lx.min(x), b.ly.min(y));
            (b.hx, b.hy) = (b.hx.max(x), b.hy.max(y));
        } else if self.map[at] != 0 {
            // C means "a point from 1 to 0", but a point that is not set is a 1 here
            self.bounds_dirty = true;
        }
        self.map[at] = (c + 1) as u8;
    }
}

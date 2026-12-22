//! C `rect.c`: the free rectangles of the map, where `create_room` puts its rooms. C keeps an
//! array of `n_rects` of which the first `rect_cnt` are live; the rest keep what was there, and
//! `split_rects` may read them, so the array keeps its length.

use nethacked_types::{COLNO, ROWNO};

use crate::world::{NhRect, SimulationWorld};

/// C `XLIM`, `YLIM` (rect.c:12-13, sp_lev.c:1404): the room's margins.
pub(super) const XLIM: i32 = 4;
pub(super) const YLIM: i32 = 3;

impl SimulationWorld {
    /// C `init_rect()`: the whole map is one free rectangle.
    // C: rect.c init_rect
    pub fn init_rect(&mut self) {
        let g = &mut self.mklev_globals;
        if g.rect.is_empty() {
            g.rect = vec![NhRect::default(); (COLNO * ROWNO) / 30];
        }
        g.rect_cnt = 1;
        g.rect[0] = NhRect {
            lx: 0,
            ly: 0,
            hx: COLNO as i16 - 1,
            hy: ROWNO as i16 - 1,
        };
    }

    /// C `free_rect()`.
    // C: rect.c free_rect
    pub fn free_rect(&mut self) {
        self.mklev_globals.rect = Vec::new();
        self.mklev_globals.rect_cnt = 0;
    }

    /// The live rectangles, `rect[0..rect_cnt]`.
    fn live_rects(&self) -> &[NhRect] {
        let g = &self.mklev_globals;
        &g.rect[..(g.rect_cnt.max(0) as usize).min(g.rect.len())]
    }

    /// C `get_rect_ind(r)`: the index of the rectangle `r`.
    // C: rect.c get_rect_ind
    fn get_rect_ind(&self, r: &NhRect) -> Option<usize> {
        self.live_rects().iter().position(|p| p == r)
    }

    /// C `get_rect(r)`: the index of a free rectangle that holds `r`.
    // C: rect.c get_rect
    pub(super) fn get_rect(&self, r: &NhRect) -> Option<usize> {
        self.live_rects()
            .iter()
            .position(|p| r.lx >= p.lx && r.ly >= p.ly && r.hx <= p.hx && r.hy <= p.hy)
    }

    /// C `rnd_rect()`: a free rectangle by chance, `None` when none is left.
    // C: rect.c rnd_rect
    pub(super) fn rnd_rect(&mut self) -> Option<usize> {
        let cnt = self.mklev_globals.rect_cnt;
        (cnt > 0).then(|| self.rn2(cnt as u32) as usize)
    }

    /// C `remove_rect(r)`: the last live rectangle takes its place.
    // C: rect.c remove_rect
    fn remove_rect(&mut self, r: &NhRect) {
        if let Some(ind) = self.get_rect_ind(r) {
            let g = &mut self.mklev_globals;
            g.rect_cnt -= 1;
            g.rect[ind] = g.rect[g.rect_cnt as usize];
        }
    }

    /// C `add_rect(r)`: a new free rectangle, unless one holds it already.
    // C: rect.c add_rect
    fn add_rect(&mut self, r: &NhRect) {
        if self.mklev_globals.rect_cnt as usize >= self.mklev_globals.rect.len() {
            return; // C: impossible("n_rects may be too small.")
        }
        if self.get_rect(r).is_some() {
            return;
        }
        let g = &mut self.mklev_globals;
        g.rect[g.rect_cnt as usize] = *r;
        g.rect_cnt += 1;
    }

    /// C `split_rects(r1, r2)`: the room `r2` takes its place in the free rectangle at `r1`
    /// (and in every one it meets); what is left round it, if wide enough, stays free.
    // C: rect.c split_rects
    pub(super) fn split_rects(&mut self, r1: usize, r2: &NhRect) {
        let old_r = self.mklev_globals.rect[r1];
        self.remove_rect(&old_r);
        let mut i = self.mklev_globals.rect_cnt - 1;
        while i >= 0 {
            let here = self.mklev_globals.rect[i as usize];
            if let Some(r) = intersect(&here, r2) {
                self.split_rects(i as usize, &r);
            }
            i -= 1;
        }
        let (r2, old) = (widen(r2), widen(&old_r));
        let room = |lx, ly, hx, hy| NhRect {
            lx: lx as i16,
            ly: ly as i16,
            hx: hx as i16,
            hy: hy as i16,
        };
        let (cols, rows) = (COLNO as i32, ROWNO as i32);
        if r2.1 - old.1 - 1 > (if old.3 < rows - 1 { 2 * YLIM } else { YLIM + 1 }) + 4 {
            self.add_rect(&room(old.0, old.1, old.2, r2.1 - 2));
        }
        if r2.0 - old.0 - 1 > (if old.2 < cols - 1 { 2 * XLIM } else { XLIM + 1 }) + 4 {
            self.add_rect(&room(old.0, old.1, r2.0 - 2, old.3));
        }
        if old.3 - r2.3 - 1 > (if old.1 > 0 { 2 * YLIM } else { YLIM + 1 }) + 4 {
            self.add_rect(&room(old.0, r2.3 + 2, old.2, old.3));
        }
        if old.2 - r2.2 - 1 > (if old.0 > 0 { 2 * XLIM } else { XLIM + 1 }) + 4 {
            self.add_rect(&room(r2.2 + 2, old.1, old.2, old.3));
        }
    }
}

/// `lx, ly, hx, hy` of a rectangle as C's `int`.
fn widen(r: &NhRect) -> (i32, i32, i32, i32) {
    (r.lx.into(), r.ly.into(), r.hx.into(), r.hy.into())
}

/// C `intersect(r1, r2, r3)`: the common part of two rectangles, if any.
// C: rect.c intersect
pub(super) fn intersect(r1: &NhRect, r2: &NhRect) -> Option<NhRect> {
    if r2.lx > r1.hx || r2.ly > r1.hy || r2.hx < r1.lx || r2.hy < r1.ly {
        return None;
    }
    let r3 = NhRect {
        lx: r2.lx.max(r1.lx),
        ly: r2.ly.max(r1.ly),
        hx: r2.hx.min(r1.hx),
        hy: r2.hy.min(r1.hy),
    };
    (r3.lx <= r3.hx && r3.ly <= r3.hy).then_some(r3)
}

impl SimulationWorld {
    /// C `rect_bounds(r1, r2, r3)`: the smallest rectangle that holds both (`sp_lev.c`'s
    /// special levels call it, M6b).
    // C: rect.c rect_bounds
    pub fn rect_bounds(r1: NhRect, r2: NhRect) -> NhRect {
        NhRect {
            lx: r1.lx.min(r2.lx),
            ly: r1.ly.min(r2.ly),
            hx: r1.hx.max(r2.hx),
            hy: r1.hy.max(r2.hy),
        }
    }
}

//! Where a long worm's tail is and what is seen of it (C worm.c
//! `see_wsegs`, `redraw_worm`, `worm_known`, `worm_cross`, `wseg_at`; the
//! tail's squares of C's `level.monsters[][]`).

use nethacked_arena::ActorId;
use nethacked_types::Coord;

use crate::world::SimulationWorld;

/// The square `<x, y>`, `None` off the edge.
fn square(x: i32, y: i32) -> Option<Coord> {
    (x >= 0 && y >= 0).then(|| Coord::new_unchecked(x as usize, y as usize))
}

impl SimulationWorld {
    /// The long worm with a segment of its tail (not the head's own one) on
    /// `c`: C's `level.monsters[x][y]` of a square where `place_worm_seg`
    /// put it.
    // C: rm.h place_worm_seg
    pub(crate) fn worm_tail_at(&self, c: Coord) -> Option<ActorId> {
        if c.x == 0 {
            return None; // off the map
        }
        let segs = &self.worms.segments;
        let n = (1..segs.len()).find(|&n| segs[n].iter().skip(1).any(|&s| s == c))?;
        let mut actors = self.arena.actors.iter();
        actors
            .find(|(_, a)| usize::from(a.mon.wormno) == n && !a.is_dead)
            .map(|(id, _)| id)
    }

    /// C `see_wsegs(worm)`: each segment of the tail is drawn again
    /// (`newsym`); the map is drawn every step.
    // C: worm.c see_wsegs
    pub fn see_wsegs(&mut self, _worm: ActorId) {}

    /// C `redraw_worm(worm)`: the worm and its tail are drawn again
    /// (`newsym`); the map is drawn every step.
    // C: worm.c redraw_worm
    pub fn redraw_worm(&mut self, _worm: ActorId) {}

    /// C `worm_known(worm)`: whether the hero sees a square of the worm,
    /// its head's or its tail's; of a monster without a tail (slot 0 holds
    /// none), C's `cansee` of its square. The caller asks about
    /// invisibility and telepathy.
    // C: worm.c worm_known
    pub fn worm_known(&self, worm: ActorId) -> bool {
        let m = &self.arena.actors[worm];
        let tail = self.worms.segments[usize::from(m.mon.wormno)]
            .iter()
            .skip(1);
        // the head's own square is C's segment under it
        let mut segs = std::iter::once(&m.coord).chain(tail);
        segs.any(|&c| c.x != 0 && self.cansee(c))
    }

    /// C `worm_cross(x1, y1, x2, y2)`: whether the diagonal step from
    /// `<x1, y1>` to `<x2, y2>` passes between two consecutive segments of
    /// one worm.
    // C: worm.c worm_cross
    pub fn worm_cross(&self, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
        if (x1 - x2).abs().max((y1 - y2).abs()) != 1 {
            return false; // C impossible(): not adjacent
        }
        if x1 == x2 || y1 == y2 {
            return false; // only a diagonal passes between segments
        }
        let (Some(a), Some(b)) = (square(x1, y2), square(x2, y1)) else {
            return false;
        };
        let Some(worm) = self.m_at(a).filter(|&w| self.m_at(b) == Some(w)) else {
            return false;
        };
        // the same monster is at both, so it is a worm: are the two
        // squares consecutive segments, whichever comes first from the end?
        let segs = &self.worms.segments[usize::from(self.arena.actors[worm].mon.wormno)];
        for i in (1..segs.len()).rev() {
            let (curr, wnxt) = (segs[i], segs[i - 1]);
            if curr == a {
                return wnxt == b;
            }
            if curr == b {
                return wnxt == a;
            }
        }
        false // should never reach here
    }

    /// C `wseg_at(worm, x, y)`: the number of the segment of `worm` on
    /// `<x, y>`, counted from the head (its own segment is 1); 0 for none.
    // C: worm.c wseg_at
    pub fn wseg_at(&self, worm: ActorId, x: i32, y: i32) -> i32 {
        let wnum = usize::from(self.arena.actors[worm].mon.wormno);
        let Some(c) = square(x, y).filter(|&c| wnum != 0 && self.m_at(c) == Some(worm)) else {
            return 0;
        };
        let segs = &self.worms.segments[wnum];
        segs.iter()
            .rposition(|&s| s == c)
            .map_or(0, |k| k as i32 + 1)
    }
}

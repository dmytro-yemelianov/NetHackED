//! C `selvar.c`: the shapes a selection draws.

use nethacked_types::{COLNO, ROWNO};

use super::Selection;
use crate::world::SimulationWorld;

/// C `SEL_GRADIENT_RADIAL` and `SEL_GRADIENT_SQUARE` (sp_lev.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelGradient {
    Radial,
    Square,
}

impl Selection {
    /// McIlroy's ellipse around `xc`, `yc` with the half axes `a` and `b`. As in C `filled` is
    /// the wrong way round: false fills it.
    // C: selvar.c selection_do_ellipse
    pub fn selection_do_ellipse(&mut self, (xc, yc): (i32, i32), (a, b): (i32, i32), filled: bool) {
        // e(x,y) = b^2*x^2 + a^2*y^2 - a^2*b^2
        let (mut x, mut y) = (0, b);
        let (la, lb) = (i64::from(a), i64::from(b));
        let (a2, b2) = (la * la, lb * lb);
        let crit1 = -(a2 / 4 + la % 2 + b2);
        let crit2 = -(b2 / 4 + lb % 2 + a2);
        let crit3 = -(b2 / 4 + lb % 2);
        let mut t = -a2 * lb; // e(x+1/2,y-1/2) - (a^2+b^2)/4
        let (mut dxt, mut dyt) = (0, -2 * a2 * lb);
        let (d2xt, d2yt) = (2 * b2, 2 * a2);
        while y >= 0 && x <= a {
            if filled {
                self.ellipse_outline(xc, yc, x, y);
            }
            // e(x+1,y-1/2) <= 0 or e(x+1/2,y) <= 0
            let wider = t + b2 * i64::from(x) <= crit1 || t + a2 * i64::from(y) <= crit3;
            // else e(x+1/2,y-1) > 0
            let lower = !wider && t - a2 * i64::from(y) > crit2;
            if !wider && !filled {
                self.ellipse_rows(xc, yc, x, y);
            }
            if !lower {
                x += 1;
                dxt += d2xt;
                t += dxt;
            }
            if !wider {
                y -= 1;
                dyt += d2yt;
                t += dyt;
            }
        }
    }

    /// The four squares of an outline at `x`, `y` from its centre.
    // C: selvar.c selection_do_ellipse
    fn ellipse_outline(&mut self, xc: i32, yc: i32, x: i32, y: i32) {
        self.selection_setpoint(xc + x, yc + y, 1);
        if x != 0 || y != 0 {
            self.selection_setpoint(xc - x, yc - y, 1);
        }
        if x != 0 && y != 0 {
            self.selection_setpoint(xc + x, yc - y, 1);
            self.selection_setpoint(xc - x, yc + y, 1);
        }
    }

    /// The two rows of a filled ellipse `y` from its centre. C's `width` is always 2x + 1.
    // C: selvar.c selection_do_ellipse
    fn ellipse_rows(&mut self, xc: i32, yc: i32, x: i32, y: i32) {
        for col in xc - x..=xc + x {
            self.selection_setpoint(col, yc - y, 1);
        }
        if y != 0 {
            for col in xc - x..=xc + x {
                self.selection_setpoint(col, yc + y, 1);
            }
        }
    }

    /// Every square within `mind` of the line `from`, `to`, and those up to `maxd` with a
    /// chance that falls to 0.
    // C: selvar.c selection_do_gradient
    pub fn selection_do_gradient(
        &mut self,
        world: &mut SimulationWorld,
        from: (i64, i64),
        to: (i64, i64),
        gtyp: SelGradient,
        (mind, maxd): (i64, i64),
    ) {
        let (mind, maxd) = (mind.min(maxd), mind.max(maxd));
        let dofs = (maxd * maxd - mind * mind).max(1);
        let dist = |dx, dy| line_dist_coord(from, to, (dx, dy));
        for (dx, dy) in (0..COLNO as i64).flat_map(|x| (0..ROWNO as i64).map(move |y| (x, y))) {
            let d0 = match gtyp {
                SelGradient::Radial => dist(dx, dy),
                SelGradient::Square => {
                    let near_from = dist(from.0, dy).max(dist(dx, from.1));
                    let near_to = dist(to.0, dy).max(dist(dx, to.1));
                    dist(dx, dy).min(near_from.min(near_to))
                }
            };
            let inside = d0 <= mind * mind
                || (d0 <= maxd * maxd && d0 - mind * mind < i64::from(world.rn2(dofs as u32)));
            if inside {
                self.selection_setpoint(dx as i32, dy as i32, 1);
            }
        }
    }

    /// Bresenham's line.
    // C: selvar.c selection_do_line
    pub fn selection_do_line(&mut self, (x1, y1): (i32, i32), (x2, y2): (i32, i32)) {
        let (mut x1, mut y1) = (x1, y1);
        let (dx, xi) = ((x2 - x1).abs(), if x1 < x2 { 1 } else { -1 });
        let (dy, yi) = ((y2 - y1).abs(), if y1 < y2 { 1 } else { -1 });
        self.selection_setpoint(x1, y1, 1);
        let steep = dx <= dy;
        let (long, short) = if steep { (dy, dx) } else { (dx, dy) };
        let (ai, bi) = ((short - long) * 2, short * 2);
        let mut d0 = bi - long;
        for _ in 0..long {
            let aside = d0 >= 0;
            d0 += if aside { ai } else { bi };
            if aside || !steep {
                x1 += xi;
            }
            if aside || steep {
                y1 += yi;
            }
            self.selection_setpoint(x1, y1, 1);
        }
    }

    /// A line whose middle is moved by chance, up to `rough`, and so on for its halves, `rec`
    /// times.
    // C: selvar.c selection_do_randline
    pub fn selection_do_randline(
        &mut self,
        world: &mut SimulationWorld,
        (x1, y1): (i32, i32),
        (x2, y2): (i32, i32),
        rough: i8,
        rec: i8,
    ) {
        if rec < 1 || (x2 == x1 && y2 == y1) {
            return;
        }
        let longest = (x2 - x1).abs().max((y2 - y1).abs());
        let rough = i32::from(rough).min(longest);
        let mid = ((x1 + x2) / 2, (y1 + y2) / 2);
        let middle = if rough < 2 {
            mid
        } else {
            let Some(middle) = moved_middle(world, mid, rough) else {
                return;
            };
            middle
        };
        if self.selection_getpoint(middle.0, middle.1) == 0 {
            self.selection_setpoint(middle.0, middle.1, 1);
        }
        let rough = ((rough * 2) / 3) as i8;
        self.selection_do_randline(world, (x1, y1), middle, rough, rec - 1);
        self.selection_do_randline(world, middle, (x2, y2), rough, rec - 1);
        self.selection_setpoint(x2, y2, 1);
    }
}

/// A square of the map up to half of `rough` from the middle. None when no square of the map is
/// so near, where C draws without end.
// C: selvar.c selection_do_randline
fn moved_middle(world: &mut SimulationWorld, mid: (i32, i32), rough: i32) -> Option<(i32, i32)> {
    let reach = |mid: i32, size: usize| {
        let low = mid - rough / 2;
        low < size as i32 && low + rough > 0
    };
    if !reach(mid.0, COLNO) || !reach(mid.1, ROWNO) {
        return None;
    }
    loop {
        let dx = world.rn2(rough as u32) as i32 - rough / 2;
        let dy = world.rn2(rough as u32) as i32 - rough / 2;
        let (mx, my) = (mid.0 + dx, mid.1 + dy);
        if (0..COLNO as i32).contains(&mx) && (0..ROWNO as i32).contains(&my) {
            return Some((mx, my));
        }
    }
}

/// The square of the distance from the line `a`, `b` to a point, by C's `float`.
// C: selvar.c line_dist_coord
fn line_dist_coord((x1, y1): (i64, i64), (x2, y2): (i64, i64), (x3, y3): (i64, i64)) -> i64 {
    let (px, py) = (x2 - x1, y2 - y1);
    let (dx, dy) = if (px, py) == (0, 0) {
        (x1 - x3, y1 - y3)
    } else {
        let s = px * px + py * py;
        let lu = ((x3 - x1) * px + (y3 - y1) * py) as f32 / s as f32;
        let lu = lu.clamp(0.0, 1.0);
        let x = (x1 as f32 + lu * px as f32) as i64;
        let y = (y1 as f32 + lu * py as f32) as i64;
        (x - x3, y - y3)
    };
    dx * dx + dy * dy
}

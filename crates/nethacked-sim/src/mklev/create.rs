//! C `sp_lev.c` `create_room` and `check_room`, and `mkmap.c` `litstate_rnd`: where a new room
//! goes, in a free rectangle of `rect.c`.

use nethacked_dungeon::room::rtype::{OROOM, VAULT};
use nethacked_types::{COLNO, ROWNO};

use super::rect::{XLIM, YLIM};
use crate::world::{NhRect, SimulationWorld};

const COLS: i32 = COLNO as i32;
const ROWS: i32 = ROWNO as i32;

/// C `check_room`'s `lowx, ddx, lowy, ddy`: a room's first floor square and its size less one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RoomArea {
    pub(crate) lowx: i32,
    pub(crate) ddx: i32,
    pub(crate) lowy: i32,
    pub(crate) ddy: i32,
}

/// C `create_room`'s arguments: place, size and alignment, `-1` for one by chance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RoomSpec {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) xal: i32,
    pub(crate) yal: i32,
    pub(crate) rtype: i8,
    pub(crate) rlit: i32,
}

impl RoomSpec {
    /// C `create_room(-1, -1, -1, -1, -1, -1, OROOM, -1)` (mklev.c:423).
    pub(crate) const ORDINARY: Self = Self {
        x: -1,
        y: -1,
        w: -1,
        h: -1,
        xal: -1,
        yal: -1,
        rtype: OROOM,
        rlit: -1,
    };
    /// C `create_vault()`: `create_room(-1, -1, 2, 2, -1, -1, VAULT, TRUE)` (mklev.c:53).
    pub(crate) const VAULT: Self = Self {
        x: -1,
        y: -1,
        w: 2,
        h: 2,
        xal: -1,
        yal: -1,
        rtype: VAULT,
        rlit: 1,
    };
}

/// One try of `create_room`'s loop: no rectangle left, a miss, or the room's place.
enum Try {
    NoRects,
    Miss,
    Hit(Placed),
}

/// Where `create_room` puts a room: the rectangle `r1` it splits with `r2`, its corner and size.
struct Placed {
    r1: usize,
    r2: NhRect,
    xabs: i32,
    yabs: i32,
    wtmp: i32,
    htmp: i32,
}

impl SimulationWorld {
    /// C `check_room(&lowx, &ddx, &lowy, &ddy, vault)`: the area, with its margins, is stone
    /// (made smaller, by chance, round what is not); `false` when it cannot be.
    // C: sp_lev.c check_room
    pub(crate) fn check_room(&mut self, a: &mut RoomArea, vault: bool) -> bool {
        let told = *a;
        let themed = self.making.as_ref().is_some_and(|m| m.in_mk_themerooms);
        let (mut hix, mut hiy) = (a.lowx + a.ddx, a.lowy + a.ddy);
        let (xlim, ylim) = (XLIM + i32::from(vault), YLIM + i32::from(vault));
        a.lowx = a.lowx.max(3);
        a.lowy = a.lowy.max(2);
        hix = hix.min(COLS - 3);
        hiy = hiy.min(ROWS - 3);
        loop {
            if hix <= a.lowx || hiy <= a.lowy {
                return false;
            }
            let xs = a.lowx - xlim..=hix + xlim;
            let ys = (a.lowy - ylim).max(0)..=(hiy + ylim).min(ROWS - 1);
            let Some((x, y)) = self.first_not_stone(xs, ys) else {
                break;
            };
            if self.rn2(3) == 0 || themed {
                return false;
            }
            if x < a.lowx {
                a.lowx = x + xlim + 1;
            } else {
                hix = x - xlim - 1;
            }
            if y < a.lowy {
                a.lowy = y + ylim + 1;
            } else {
                hiy = y - ylim - 1;
            }
        }
        a.ddx = hix - a.lowx;
        a.ddy = hiy - a.lowy;
        // a themed room's area may not change in every way at once
        let changed =
            told.lowx != a.lowx && told.ddx != a.ddx && told.lowy != a.lowy && told.ddy != a.ddy;
        !(themed && changed)
    }

    /// The first square of `xs` by `ys` (column by column) that is not stone.
    fn first_not_stone(
        &self,
        xs: std::ops::RangeInclusive<i32>,
        ys: std::ops::RangeInclusive<i32>,
    ) -> Option<(i32, i32)> {
        xs.filter(|&x| x > 0 && x < COLS)
            .find_map(|x| ys.clone().find(|&y| !self.is_stone(x, y)).map(|y| (x, y)))
    }

    /// C `create_room(x, y, w, h, xal, yal, rtype, rlit)`: a room in a free rectangle, at
    /// random or where `spec` says; a vault is only placed (`gv.vault_x`, `gv.vault_y`).
    // C: sp_lev.c create_room
    pub(crate) fn create_room(&mut self, spec: RoomSpec) -> bool {
        let rtype = if spec.rtype == -1 { OROOM } else { spec.rtype };
        let vault = rtype == VAULT;
        let lim = i32::from(vault);
        let (xlim, ylim) = (XLIM + lim, YLIM + lim);
        let rlit = self.litstate_rnd(spec.rlit);
        let random = spec.x < 0 && spec.y < 0 && spec.w < 0 && spec.xal < 0 && spec.yal < 0;
        let mut trycnt = 0;
        let p = loop {
            let got = if random || vault {
                self.room_in_rnd_rect(vault, (xlim, ylim))
            } else {
                self.room_where_told(spec, vault)
            };
            trycnt += 1;
            match got {
                Try::NoRects => return false,
                Try::Hit(p) => break p,
                Try::Miss if trycnt > 100 => return false,
                Try::Miss => {}
            }
        };
        self.split_rects(p.r1, &p.r2);
        if vault {
            self.move_ctx.vault_x = p.xabs as i16;
            self.move_ctx.vault_y = p.yabs as i16;
        } else {
            let nroom = self.level.rooms.len();
            self.mklev_globals.smeq[nroom] = nroom as i8;
            let (hix, hiy) = (p.xabs + p.wtmp - 1, p.yabs + p.htmp - 1);
            self.add_room((p.xabs, p.yabs, hix, hiy), rlit, rtype, false);
        }
        true
    }

    /// `create_room`'s room at random: in a free rectangle by chance, of a size by chance.
    // C: sp_lev.c create_room
    fn room_in_rnd_rect(&mut self, vault: bool, (xlim, ylim): (i32, i32)) -> Try {
        let Some(r1) = self.rnd_rect() else {
            return Try::NoRects;
        };
        let r = self.mklev_globals.rect[r1];
        let (lx, ly, hx, hy) = (
            i32::from(r.lx),
            i32::from(r.ly),
            i32::from(r.hx),
            i32::from(r.hy),
        );
        let (dx, mut dy) = self.rnd_room_size(vault, hx - lx);
        let xborder = border(lx, hx, xlim, COLS);
        let yborder = border(ly, hy, ylim, ROWS);
        if hx - lx < dx + 3 + xborder || hy - ly < dy + 3 + yborder {
            return Try::Miss;
        }
        let (x0, y0) = (if lx > 0 { lx } else { 3 }, if ly > 0 { ly } else { 2 });
        let xabs = lx + (if lx > 0 { xlim } else { 3 }) + self.rn2_i(hx - x0 - dx - xborder + 1);
        let mut yabs =
            ly + (if ly > 0 { ylim } else { 2 }) + self.rn2_i(hy - y0 - dy - yborder + 1);
        let nroom = self.level.rooms.len() as i32;
        if ly == 0
            && hy >= ROWS - 1
            && (nroom == 0 || self.rn2_i(nroom) == 0)
            && (yabs + dy > ROWS / 2)
        {
            yabs = self.rn1(3, 2);
            if nroom < 4 && dy > 1 {
                dy -= 1;
            }
        }
        let mut a = RoomArea {
            lowx: xabs,
            ddx: dx,
            lowy: yabs,
            ddy: dy,
        };
        if !self.check_room(&mut a, vault) {
            return Try::Miss;
        }
        let (wtmp, htmp) = (a.ddx + 1, a.ddy + 1);
        let r2 = rect(a.lowx - 1, a.lowy - 1, a.lowx + wtmp, a.lowy + htmp);
        let (xabs, yabs) = (a.lowx, a.lowy);
        Try::Hit(Placed {
            r1,
            r2,
            xabs,
            yabs,
            wtmp,
            htmp,
        })
    }

    /// `create_room`'s size of a room at random, less one: a vault's is one by one.
    // C: sp_lev.c create_room
    fn rnd_room_size(&mut self, vault: bool, width: i32) -> (i32, i32) {
        if vault {
            return (1, 1);
        }
        let dx = 2 + self.rn2(if width > 28 { 12 } else { 8 }) as i32;
        let dy = 2 + self.rn2(4) as i32;
        if dx * dy > 50 {
            return (dx, 50 / dx);
        }
        (dx, dy)
    }

    /// `create_room`'s room where its caller says, in the fifth of the map it names.
    // C: sp_lev.c create_room
    fn room_where_told(&mut self, spec: RoomSpec, vault: bool) -> Try {
        let (mut xtmp, mut ytmp, mut wtmp, mut htmp) = (spec.x, spec.y, spec.w, spec.h);
        let mut rndpos = 0;
        if xtmp < 0 && ytmp < 0 {
            xtmp = self.rnd(5) as i32;
            ytmp = self.rnd(5) as i32;
            rndpos = 1;
        }
        if wtmp < 0 || htmp < 0 {
            wtmp = self.rn1(15, 3);
            htmp = self.rn1(8, 2);
        }
        let xal = if spec.xal == -1 {
            self.rnd(3) as i32
        } else {
            spec.xal
        };
        let yal = if spec.yal == -1 {
            self.rnd(3) as i32
        } else {
            spec.yal
        };
        let mut xabs = ((xtmp - 1) * COLS) / 5 + 1 + aligned(xal, COLS / 5 - wtmp);
        let mut yabs = ((ytmp - 1) * ROWS) / 5 + 1 + aligned(yal, ROWS / 5 - htmp);
        if xabs + wtmp - 1 > COLS - 2 {
            xabs = COLS - wtmp - 3;
        }
        xabs = xabs.max(2);
        if yabs + htmp - 1 > ROWS - 2 {
            yabs = ROWS - htmp - 3;
        }
        yabs = yabs.max(2);
        let r2 = rect(
            xabs - 1,
            yabs - 1,
            xabs + wtmp + rndpos,
            yabs + htmp + rndpos,
        );
        let Some(r1) = self.get_rect(&r2) else {
            return Try::Miss;
        };
        let mut a = RoomArea {
            lowx: xabs,
            ddx: wtmp,
            lowy: yabs,
            ddy: htmp,
        };
        if !self.check_room(&mut a, vault) {
            return Try::Miss;
        }
        // C keeps the size it was given, not the one check_room leaves
        Try::Hit(Placed {
            r1,
            r2,
            xabs: a.lowx,
            yabs: a.lowy,
            wtmp,
            htmp,
        })
    }

    /// `rn2` of a C `int` that is positive.
    pub(super) fn rn2_i(&mut self, x: i32) -> i32 {
        self.rn2(x.max(0) as u32) as i32
    }

    /// C `litstate_rnd(litstate)`: a room is lit by chance when `litstate` is negative, less
    /// often the deeper it is.
    // C: mkmap.c litstate_rnd
    pub(crate) fn litstate_rnd(&mut self, litstate: i32) -> bool {
        if litstate < 0 {
            let depth = self.depth(self.u_uz()).unsigned_abs();
            return self.rnd(1 + depth) < 11 && self.rn2(77) != 0;
        }
        litstate != 0
    }
}

/// The shift of `create_room`'s alignment `al` in a fifth of the map with `room` to spare:
/// C `SPLEV_LEFT` / `TOP` (1) none, `SPLEV_RIGHT` / `BOTTOM` (5) all of it, `SPLEV_CENTER`
/// (3) half (sp_lev.c:166-173).
fn aligned(al: i32, room: i32) -> i32 {
    match al {
        5 => room,
        3 => room / 2,
        _ => 0,
    }
}

/// `create_room`'s margin in a rectangle from `lo` to `hi` of a map `max` wide: two limits
/// within it, one and a square at the map's edge.
fn border(lo: i32, hi: i32, lim: i32, max: i32) -> i32 {
    if lo > 0 && hi < max - 1 {
        2 * lim
    } else {
        lim + 1
    }
}

/// An `NhRect` of C's `int`s.
fn rect(lx: i32, ly: i32, hx: i32, hy: i32) -> NhRect {
    NhRect {
        lx: lx as i16,
        ly: ly as i16,
        hx: hx as i16,
        hy: hy as i16,
    }
}

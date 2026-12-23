//! C `selvar.c`: what is made of a selection and chosen from it.

use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_types::{Coord, COLNO, ROWNO};

use super::{squares_of, Selection};
use crate::monmove::isok;
use crate::world::{NhRect, SimulationWorld};

/// C `int (*selection_flood_check_func)(coordxy, coordxy)`.
pub type FloodChk = fn(&SimulationWorld, i32, i32) -> bool;

/// C `W_*` (sp_lev.h): the directions a selection grows in.
pub const W_RANDOM: i32 = -1;
pub const W_NORTH: i32 = 1;
pub const W_SOUTH: i32 = 2;
pub const W_EAST: i32 = 4;
pub const W_WEST: i32 = 8;
pub const W_ANY: i32 = W_NORTH | W_SOUTH | W_EAST | W_WEST;

/// A growth in the directions of the mask reaches a square from the one `(dx, dy)` away. A
/// diagonal needs both of its directions.
// C: selvar.c selection_do_grow
const GROWTH: [(i32, i32, i32); 8] = [
    (W_WEST, 1, 0),
    (W_WEST | W_NORTH, 1, 1),
    (W_NORTH, 0, 1),
    (W_NORTH | W_EAST, -1, 1),
    (W_EAST, -1, 0),
    (W_EAST | W_SOUTH, -1, -1),
    (W_SOUTH, 0, -1),
    (W_SOUTH | W_WEST, 1, -1),
];

impl Selection {
    // C: selvar.c selection_not
    pub fn selection_not(&mut self) {
        let (wid, hei) = (self.wid, self.hei);
        for (x, y) in (0..wid).flat_map(|x| (0..hei).map(move |y| (x, y))) {
            let set = self.selection_getpoint(x, y) != 0;
            self.selection_setpoint(x, y, i32::from(!set));
        }
        self.selection_recalc_bounds();
    }

    /// Each square with a chance of `percent`.
    // C: selvar.c selection_filter_percent
    pub fn selection_filter_percent(
        &mut self,
        world: &mut SimulationWorld,
        percent: i32,
    ) -> Selection {
        let mut ret = Selection::selection_new();
        self.selection_recalc_bounds();
        for (x, y) in self.by_columns() {
            if (world.rn2(100) as i32) < percent {
                ret.selection_setpoint(x, y, 1);
            }
        }
        ret
    }

    /// The squares whose `typ` matches. `lit` is 0 or 1 for unlit or lit ones, -1 for each by
    /// chance, else any.
    // C: selvar.c selection_filter_mapchar
    pub fn selection_filter_mapchar(
        &mut self,
        world: &mut SimulationWorld,
        typ: i16,
        lit: i32,
    ) -> Selection {
        let mut ret = Selection::selection_new();
        self.selection_recalc_bounds();
        for (x, y) in self.by_columns() {
            let at = Coord::new_unchecked(x as usize, y as usize);
            if !world.match_maptyps(typ, i16::from(world.level.get_tile(at).typ())) {
                continue;
            }
            match lit {
                -1 => ret.selection_setpoint(x, y, world.rn2(2) as i32),
                0 | 1 => {
                    if world.level.lit_at(at) == (lit == 1) {
                        ret.selection_setpoint(x, y, 1);
                    }
                }
                _ => ret.selection_setpoint(x, y, 1),
            }
        }
        ret
    }

    /// A square by chance, which leaves the selection with `removeit`. None where C returns 0
    /// and sets `x` and `y` to -1.
    // C: selvar.c selection_rndcoord
    pub fn selection_rndcoord(
        &mut self,
        world: &mut SimulationWorld,
        removeit: bool,
    ) -> Option<Coord> {
        self.selection_recalc_bounds();
        let squares = self.by_columns();
        if squares.is_empty() {
            return None;
        }
        let (x, y) = squares[world.rn2(squares.len() as u32) as usize];
        if removeit {
            self.selection_setpoint(x, y, 0);
        }
        Some(Coord::new_unchecked(x as usize, y as usize))
    }

    /// One square more in the directions of `dir`, a mask of `W_*`. For `W_RANDOM` the caller
    /// gives what `random_wdir` drew: C draws it here, before it looks at the squares.
    // C: selvar.c selection_do_grow
    pub fn selection_do_grow(&mut self, dir: i32) {
        let mut rect = NhRect::default();
        self.selection_getbounds(&mut rect);
        let around = NhRect {
            lx: (rect.lx - 1).max(0),
            ly: (rect.ly - 1).max(0),
            hx: (rect.hx + 1).min(COLNO as i16 - 1),
            hy: (rect.hy + 1).min(ROWNO as i16 - 1),
        };
        let grown: Vec<(i32, i32)> = squares_of(around)
            .filter(|&(x, y)| {
                GROWTH.iter().any(|&(mask, dx, dy)| {
                    dir & mask == mask && self.selection_getpoint(x + dx, y + dy) != 0
                })
            })
            .collect();
        for (x, y) in grown {
            self.selection_setpoint(x, y, 1);
        }
    }

    /// Adds the squares that `set_selection_floodfillchk`'s test accepts and that hang together
    /// with `x`, `y`, which is added untested. Without a test it adds none.
    // C: selvar.c selection_floodfill
    pub fn selection_floodfill(
        &mut self,
        world: &SimulationWorld,
        x: i32,
        y: i32,
        diagonals: bool,
    ) {
        const DIRS: [(i32, i32); 8] = [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (-1, -1),
            (-1, 1),
            (1, -1),
        ];
        let Some(check) = world
            .making
            .as_ref()
            .and_then(|making| making.floodfill_chk)
        else {
            return;
        };
        let dirs = if diagonals { &DIRS[..] } else { &DIRS[..4] };
        let mut tmp = Selection::selection_new();
        let mut stack = vec![(x, y)];
        while let Some((x, y)) = stack.pop() {
            if isok(x, y).is_some() {
                self.selection_setpoint(x, y, 1);
                tmp.selection_setpoint(x, y, 1);
            }
            for (mx, my) in dirs.iter().map(|(dx, dy)| (x + dx, y + dy)) {
                if isok(mx, my).is_some()
                    && check(world, mx, my)
                    && tmp.selection_getpoint(mx, my) == 0
                    && !sel_flood_havepoint(mx, my, &stack)
                {
                    stack.push((mx, my));
                }
            }
        }
    }

    /// `func` holds C's `arg`. C keeps the bounds it finds: call `selection_recalc_bounds` on
    /// the file's own selection first, for `|`, `&`, `~` and `-` read them as they are.
    // C: selvar.c selection_iterate
    pub fn selection_iterate(&self, func: &mut dyn FnMut(i32, i32)) {
        for (x, y) in self.by_columns() {
            if isok(x, y).is_some() {
                func(x, y);
            }
        }
    }

    /// Not a rectangle, or one with holes.
    // C: selvar.c selection_is_irregular
    pub fn selection_is_irregular(&mut self) -> bool {
        let mut rect = NhRect::default();
        self.selection_getbounds(&mut rect);
        squares_of(rect).any(|(x, y)| isok(x, y).is_some() && self.selection_getpoint(x, y) == 0)
    }

    // C: selvar.c selection_size_description
    pub fn selection_size_description(&mut self) -> String {
        let mut rect = NhRect::default();
        self.selection_getbounds(&mut rect);
        let (dx, dy) = (rect.hx - rect.lx + 1, rect.hy - rect.ly + 1);
        let shape = if self.selection_is_irregular() {
            "irregularly shaped"
        } else if dx == dy {
            "square"
        } else {
            "rectangular"
        };
        format!("{shape} {dx} by {dy}")
    }

    // not modelled: selection_force_newsyms, which draws again the squares `getpos` marked: the
    // frontends mark them themselves (interface, M8)
}

/// Whether the square waits on the stack already.
// C: selvar.c sel_flood_havepoint
fn sel_flood_havepoint(x: i32, y: i32, stack: &[(i32, i32)]) -> bool {
    stack.contains(&(x, y))
}

impl SimulationWorld {
    // C: selvar.c set_selection_floodfillchk
    pub fn set_selection_floodfillchk(&mut self, f: FloodChk) {
        self.making_mut().floodfill_chk = Some(f);
    }

    /// The squares of a room but for its edges; without one those of the coder's room, or none.
    // C: selvar.c selection_from_mkroom
    pub fn selection_from_mkroom(&self, croom: Option<usize>) -> Selection {
        let mut sel = Selection::selection_new();
        let croom = croom.or_else(|| self.coder_croom());
        let Some((rmno, room)) = croom.and_then(|i| Some((i, self.svr_room(i)?))) else {
            return sel;
        };
        let rmno = rmno + usize::from(ROOMOFFSET);
        // C's lx..hx, ly..hy: the engine's rooms have their walls in them
        for y in room.y1 as i32 + 1..room.y2 as i32 {
            for x in room.x1 as i32 + 1..room.x2 as i32 {
                let sq = isok(x, y).map(|at| self.level.sq(at));
                if sq.is_some_and(|sq| !sq.edge && usize::from(sq.roomno) == rmno) {
                    sel.selection_setpoint(x, y, 1);
                }
            }
        }
        sel
    }
}

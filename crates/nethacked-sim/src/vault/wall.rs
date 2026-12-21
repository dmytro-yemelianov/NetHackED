//! C's wall modes (rm.h:361-367, display.c "Wall Angle"): which side of a
//! wall is unfinished. The engine's `Tile` holds none; the guard's fake
//! corridor keeps the mode of the wall it opens (`fakecorr[].flags`).

use nethacked_types::Coord;

use super::typ::{
    is_stwall, typ_of, BLCORNER, BRCORNER, CORR, HWALL, SCORR, TLCORNER, TRCORNER, VWALL,
};
use crate::world::SimulationWorld;

/// C `WM_W_LEFT`, `WM_W_TOP` (rm.h:361, 363).
const WM_W_LEFT: u8 = 1;
/// C `WM_W_RIGHT`, `WM_W_BOTTOM` (rm.h:362, 364).
const WM_W_RIGHT: u8 = 2;
/// C `WM_C_OUTER` (rm.h:366).
const WM_C_OUTER: u8 = 1;
/// C `WM_C_INNER` (rm.h:367).
const WM_C_INNER: u8 = 2;
/// C `SDOOR` (rm.h:70).
const SDOOR: i8 = 14;

impl SimulationWorld {
    /// C `xy_set_wall_state(x, y)`: the wall mode of the square `c` as a
    /// wall of C's `typ`; 0 for what has none.
    // not modelled: the modes of T walls and crosswalls (set_twall,
    // set_crosswall), which the engine's map holds as plain walls (M8)
    // C: display.c xy_set_wall_state
    pub(super) fn xy_set_wall_state(&self, c: Coord, typ: i8) -> u8 {
        match typ {
            VWALL => self.set_wall_mode(c, false),
            HWALL => self.set_wall_mode(c, true),
            TLCORNER => self.set_corn(c, [(-1, -1), (0, -1), (-1, 0)], (1, 1)),
            TRCORNER => self.set_corn(c, [(0, -1), (1, -1), (1, 0)], (-1, 1)),
            BLCORNER => self.set_corn(c, [(0, 1), (-1, 1), (-1, 0)], (1, -1)),
            BRCORNER => self.set_corn(c, [(1, 0), (1, 1), (0, 1)], (-1, -1)),
            _ => 0,
        }
    }

    /// C `check_pos(x, y, which)`: the square a step `by` from `c` implies
    /// an unfinished exterior: rock, a wall or a corridor.
    // C: display.c check_pos
    fn check_pos(&self, c: Coord, by: (i32, i32)) -> bool {
        let at = crate::monmove::isok(c.x as i32 + by.0, c.y as i32 + by.1);
        at.is_none_or(|at| {
            let typ = typ_of(self.level.get_tile(at)).0;
            is_stwall(typ) || [CORR, SCORR, SDOOR].contains(&typ)
        })
    }

    /// C `set_wall(x, y, horiz)`: the mode of a horizontal or vertical wall.
    // C: display.c set_wall
    fn set_wall_mode(&self, c: Coord, horiz: bool) -> u8 {
        let (one, two) = if horiz {
            ((0, -1), (0, 1))
        } else {
            ((-1, 0), (1, 0))
        };
        match (self.check_pos(c, one), self.check_pos(c, two)) {
            (true, false) => WM_W_LEFT,
            (false, true) => WM_W_RIGHT,
            _ => 0, // more_than_one, or finished on both sides
        }
    }

    /// C `set_corn`: the mode of a corner wall, `inner` its inner square.
    // C: display.c set_corn
    fn set_corn(&self, c: Coord, outer: [(i32, i32); 3], inner: (i32, i32)) -> u8 {
        if self.check_pos(c, inner) {
            WM_C_INNER
        } else if outer.into_iter().all(|by| self.check_pos(c, by)) {
            WM_C_OUTER
        } else {
            0 // finished walls on all sides
        }
    }
}

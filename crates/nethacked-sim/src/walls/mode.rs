//! C's wall modes (rm.h:361-378): which side of a wall is unfinished, for
//! the walls and the secret doors of a level.

use nethacked_dungeon::{SqRoom, WM_MASK};
use nethacked_types::{Coord, Tile, WallType, COLNO, ROWNO};

use crate::vault::typ::{is_stwall, typ_of};
use crate::world::SimulationWorld;

/// C `WM_W_LEFT`, `WM_W_TOP` (rm.h:361, 363).
pub(super) const WM_W_LEFT: u8 = 1;
/// C `WM_W_RIGHT`, `WM_W_BOTTOM` (rm.h:362, 364).
pub(super) const WM_W_RIGHT: u8 = 2;
/// C `WM_C_OUTER`, `WM_C_INNER` (rm.h:366).
pub(super) const WM_C_OUTER: u8 = 1;
pub(super) const WM_C_INNER: u8 = 2;
/// C `WM_T_LONG`, `WM_T_BL`, `WM_T_BR` (rm.h:369).
pub(super) const WM_T_LONG: u8 = 1;
pub(super) const WM_T_BL: u8 = 2;
pub(super) const WM_T_BR: u8 = 3;
/// C `WM_X_TL` to `WM_X_BLTR` (rm.h:373).
pub(super) const WM_X_TL: u8 = 1;
pub(super) const WM_X_TR: u8 = 2;
pub(super) const WM_X_BL: u8 = 3;
pub(super) const WM_X_BR: u8 = 4;
pub(super) const WM_X_TLBR: u8 = 5;
pub(super) const WM_X_BLTR: u8 = 6;

/// C `SDOOR` (rm.h:70).
pub(crate) const SDOOR: i8 = 14;

/// The level's maker wrote more of the square than its walls' mode and what
/// the hero saw.
fn made(sq: &SqRoom) -> bool {
    let bare = SqRoom {
        seenv: 0,
        wall_mode: 0,
        ..*sq
    };
    bare != SqRoom::default()
}

/// A step from a square to one beside it.
type Step = (i32, i32);

impl SimulationWorld {
    /// C `set_wall_state()`: the mode of every wall of the level.
    // C: display.c set_wall_state
    pub fn set_wall_state(&mut self) {
        for x in 0..COLNO {
            for y in 0..ROWNO {
                self.xy_set_wall_state(Coord::new_unchecked(x, y));
            }
        }
    }

    /// C `xy_set_wall_state(x, y)`: the mode of the wall or secret door at
    /// `c`; another square keeps its `wall_info`.
    // C: display.c xy_set_wall_state
    pub(crate) fn xy_set_wall_state(&mut self, c: Coord) {
        let wmode = match self.level.get_tile(c) {
            Tile::SecretDoor { .. } => self.set_wall_mode(c, self.rm_horizontal(c)),
            Tile::Wall { typ } => self.wall_mode_of(c, *typ),
            _ => return, // don't set wall info
        };
        let info = self.level.wall_info(c) & !WM_MASK | wmode;
        self.level.set_wall_info(c, info);
    }

    // C: display.c xy_set_wall_state
    fn wall_mode_of(&self, c: Coord, typ: WallType) -> u8 {
        match typ {
            WallType::Vertical => self.set_wall_mode(c, false),
            WallType::Horizontal => self.set_wall_mode(c, true),
            WallType::TdWall => self.set_twall(c, [(0, -1), (-1, 1), (1, 1)]),
            WallType::TuWall => self.set_twall(c, [(0, 1), (1, -1), (-1, -1)]),
            WallType::TlWall => self.set_twall(c, [(1, 0), (-1, -1), (-1, 1)]),
            WallType::TrWall => self.set_twall(c, [(-1, 0), (1, 1), (1, -1)]),
            WallType::TlCorner => self.set_corn(c, [(-1, -1), (0, -1), (-1, 0)], (1, 1)),
            WallType::TrCorner => self.set_corn(c, [(0, -1), (1, -1), (1, 0)], (-1, 1)),
            WallType::BlCorner => self.set_corn(c, [(0, 1), (-1, 1), (-1, 0)], (1, -1)),
            WallType::BrCorner => self.set_corn(c, [(1, 0), (1, 1), (0, 1)], (-1, -1)),
            WallType::CrossWall => self.set_crosswall(c),
        }
    }

    /// C `check_pos(x, y, which)`: the square a step `by` from `c` implies
    /// an unfinished exterior: rock, a wall or a corridor.
    // C: display.c check_pos
    fn check_pos(&self, c: Coord, by: Step) -> bool {
        let at = crate::monmove::isok(c.x as i32 + by.0, c.y as i32 + by.1);
        at.is_none_or(|at| {
            let tile = self.level.get_tile(at);
            let hidden = matches!(tile, Tile::SecretCorr | Tile::SecretDoor { .. });
            tile.is_stwall() || *tile == Tile::Corr || hidden
        })
    }

    /// C `set_twall`: the mode of a T wall, by the square beyond its long
    /// side and those in its two angles.
    // C: display.c set_twall
    fn set_twall(&self, c: Coord, [long, bl, br]: [Step; 3]) -> u8 {
        let is = [long, bl, br].map(|by| self.check_pos(c, by));
        match is {
            [true, false, false] => WM_T_LONG,
            [false, true, false] => WM_T_BL,
            [false, false, true] => WM_T_BR,
            _ => 0, // more_than_one, or finished on all sides
        }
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
    fn set_corn(&self, c: Coord, outer: [Step; 3], inner: Step) -> u8 {
        if self.check_pos(c, inner) {
            WM_C_INNER
        } else if outer.into_iter().all(|by| self.check_pos(c, by)) {
            WM_C_OUTER
        } else {
            0 // finished walls on all sides
        }
    }

    /// C `set_crosswall(x, y)`: the mode of a crosswall, by the squares in
    /// its four angles.
    // C: display.c set_crosswall
    fn set_crosswall(&self, c: Coord) -> u8 {
        let angles = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
        match angles.map(|by| self.check_pos(c, by)) {
            [true, false, true, false] => WM_X_TLBR,
            [false, true, false, true] => WM_X_BLTR,
            [true, false, false, false] => WM_X_TL,
            [false, true, false, false] => WM_X_TR,
            [false, false, true, false] => WM_X_BR,
            [false, false, false, true] => WM_X_BL,
            _ => 0,
        }
    }

    /// C `levl[x][y].horizontal` of a door. A level that was not made with
    /// it says nothing of the square but what the hero saw of it.
    // C: rm.h horizontal
    pub(crate) fn rm_horizontal(&self, c: Coord) -> bool {
        match self.level.sq.get(&c) {
            Some(sq) if made(sq) => sq.horizontal,
            _ => self.in_horizontal_wall(c),
        }
    }

    /// C `levl[x][y].flags`: a door's mask, or a wall's `wall_info` with what
    /// its tile keeps.
    // C: rm.h flags
    pub(crate) fn rm_flags(&self, c: Coord) -> u8 {
        let (typ, flags) = typ_of(self.level.get_tile(c));
        match is_stwall(typ) || typ == SDOOR {
            true => flags | self.level.wall_info(c),
            false => flags,
        }
    }

    /// C `levl[x][y].flags = flags` of a square whose tile is set: what its
    /// tile does not keep.
    // C: rm.h flags
    pub(crate) fn set_rm_flags(&mut self, c: Coord, flags: u8) {
        let info = match typ_of(self.level.get_tile(c)).0 {
            SDOOR => flags & WM_MASK, // the rest is the door's mask
            typ if is_stwall(typ) => flags,
            _ => 0,
        };
        self.level.set_wall_info(c, info);
    }
}

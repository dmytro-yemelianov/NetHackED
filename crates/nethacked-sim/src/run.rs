//! Running, rushing and `domove` (hack.c, cmd.c): card R1.

mod cmd;
mod domove;
mod fight;
mod look;
mod squares;

pub(crate) use cmd::{DOMOVE_RUSH, DOMOVE_WALK};

use nethacked_types::{Coord, Direction};

/// C's `u.dx`, `u.dy` and `u.last_str_turn` while the hero walks, runs or travels: the way
/// of her next step and the turns `lookaround` has made since the run began. C keeps them in
/// `struct you` between the moves of a run; the engine has no field for them (X1), so the
/// command and the loop of its moves (`domove_turns`) hold them, and `lookaround` and
/// `findtravelpath` take them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UDir {
    pub dx: i32,
    pub dy: i32,
    pub last_str_turn: i32,
    /// C `iflags.menu_requested`: the command came after the `m` prefix.
    pub menu_requested: bool,
}

impl UDir {
    /// The way of `dir` (C `u.dx = xdir[dir]`, `u.dy = ydir[dir]`).
    pub fn of(dir: Direction) -> Self {
        let (dx, dy) = dir.delta();
        Self {
            dx: dx as i32,
            dy: dy as i32,
            last_str_turn: 0,
            menu_requested: false,
        }
    }

    /// The way from `from` to `to`, a square next to it.
    pub(crate) fn between(from: Coord, to: Coord) -> Self {
        Self {
            dx: to.x as i32 - from.x as i32,
            dy: to.y as i32 - from.y as i32,
            ..Self::default()
        }
    }

    /// C `xytod(u.dx, u.dy)`: the direction of the way, `Direction::None` for none.
    pub fn dir(self) -> Direction {
        match (self.dx.signum(), self.dy.signum()) {
            (0, -1) => Direction::North,
            (1, -1) => Direction::NorthEast,
            (1, 0) => Direction::East,
            (1, 1) => Direction::SouthEast,
            (0, 1) => Direction::South,
            (-1, 1) => Direction::SouthWest,
            (-1, 0) => Direction::West,
            (-1, -1) => Direction::NorthWest,
            _ => Direction::None,
        }
    }
}

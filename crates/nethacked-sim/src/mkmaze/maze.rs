//! C `mkmaze.c`: a maze dug from rock, its corridors widened, and a random place in it.

use nethacked_types::{Coord, COLNO, ROWNO};

use crate::monmove::isok;
use crate::splev::lua::location::{square, X_MAZE_MAX, Y_MAZE_MAX};
use crate::splev::lua::mapchr::{tile_of_typ, HWALL, ROOM, STONE};
use crate::vault::typ::{CORR, DOOR};
use crate::world::SimulationWorld;

/// C `gx.x_maze_max`, `gy.y_maze_max`: the last column and row of a maze.
#[derive(Debug, Clone, Copy)]
struct MazeMax {
    x: i32,
    y: i32,
}

/// The whole level's.
const WHOLE: MazeMax = MazeMax {
    x: X_MAZE_MAX,
    y: Y_MAZE_MAX,
};

/// C `mz_move(x, y, dir)`: north, east, south, west.
// C: mkmaze.c mz_move
fn mz_move((x, y): (i32, i32), dir: usize) -> (i32, i32) {
    let (dx, dy) = [(0, -1), (1, 0), (0, 1), (-1, 0)][dir];
    (x + dx, y + dy)
}

impl MazeMax {
    // C: mkmaze.c maze_inbounds
    fn inbounds(self, (x, y): (i32, i32)) -> bool {
        x >= 2 && y >= 2 && x < self.x && y < self.y && isok(x, y).is_some()
    }
}

/// C `ACCESSIBLE(typ)` (rm.h:125).
fn accessible(typ: i8) -> bool {
    typ >= DOOR
}

impl SimulationWorld {
    /// C `levl[x][y].typ`.
    fn maze_typ(&self, (x, y): (i32, i32)) -> i8 {
        square(x, y).map_or(STONE, |c| self.level.get_tile(c).typ() as i8)
    }

    /// C `levl[x][y].typ = typ`.
    fn set_maze_typ(&mut self, (x, y): (i32, i32), typ: i8) {
        if let (Some(c), Some(tile)) = (square(x, y), tile_of_typ(typ)) {
            self.level.set_tile(c, tile);
        }
    }

    /// The floor of the level's maze: C's `corrmaze ? CORR : ROOM`.
    fn maze_floor(&self) -> i8 {
        if self.level.flags.corrmaze {
            CORR
        } else {
            ROOM
        }
    }

    /// Whether two steps by `dir` is rock that the maze may still take.
    // C: mkmaze.c okay
    fn okay(&self, at: (i32, i32), dir: usize, max: MazeMax) -> bool {
        let (x, y) = mz_move(mz_move(at, dir), dir);
        x >= 3 && y >= 3 && x <= max.x && y <= max.y && self.maze_typ((x, y)) == STONE
    }

    /// Where the maze begins.
    // C: mkmaze.c maze0xy
    fn maze0xy(&mut self, max: MazeMax) -> (i32, i32) {
        let x = 3 + 2 * self.rn2(((max.x >> 1) - 1) as u32) as i32;
        let y = 3 + 2 * self.rn2(((max.y >> 1) - 1) as u32) as i32;
        (x, y)
    }

    /// C `walkfrom(x, y, typ)`: a maze of `typ` (0: the level's own floor) dug from `x, y`
    /// through the rock.
    // C: mkmaze.c walkfrom
    pub fn walkfrom(&mut self, x: i32, y: i32, typ: i16) {
        self.walkfrom_within((x, y), typ as i8, WHOLE);
    }

    /// Each entry of `walks` is one of C's nested calls. A call's own `x, y` go on to the
    /// square its nested call began at, so a square is looked at again by its caller alone and
    /// not once more: rock with a way to it may stay (C's `MICRO` variant, which this is not,
    /// looks until there is none).
    // C: mkmaze.c walkfrom
    fn walkfrom_within(&mut self, start: (i32, i32), typ: i8, max: MazeMax) {
        let typ = if typ == 0 { self.maze_floor() } else { typ };
        self.walk_begins(start, typ);
        let mut walks = vec![start];
        while let Some(&at) = walks.last() {
            let mut dirs = [0; 4];
            let mut q = 0;
            for dir in (0..4).filter(|&dir| self.okay(at, dir, max)) {
                dirs[q] = dir;
                q += 1;
            }
            if q == 0 {
                walks.pop();
                continue;
            }
            let dir = dirs[self.rn2(q as u32) as usize];
            let between = mz_move(at, dir);
            self.set_maze_typ(between, typ);
            let next = mz_move(between, dir);
            if let Some(own) = walks.last_mut() {
                *own = next;
            }
            self.walk_begins(next, typ);
            walks.push(next);
        }
    }

    // C: mkmaze.c walkfrom
    fn walk_begins(&mut self, at: (i32, i32), typ: i8) {
        // might still be on edge of MAP, so don't overwrite
        if self.maze_typ(at) != DOOR {
            self.set_maze_typ(at, typ);
            if let Some(c) = square(at.0, at.1) {
                self.level.set_wall_info(c, 0);
            }
        }
    }

    /// Every dead end that can be is opened to the corridor behind it.
    // C: mkmaze.c maze_remove_deadends
    fn maze_remove_deadends(&mut self, typ: i8, max: MazeMax) {
        for x in 2..max.x {
            for y in 2..max.y {
                if !accessible(self.maze_typ((x, y))) || x % 2 == 0 || y % 2 == 0 {
                    continue;
                }
                let (mut dirok, mut idx, mut idx2) = ([0; 4], 0, 0);
                for dir in 0..4 {
                    let wall = mz_move((x, y), dir);
                    let past = mz_move(wall, dir);
                    if !max.inbounds(wall) || !max.inbounds(past) {
                        idx2 += 1;
                    } else if !accessible(self.maze_typ(wall)) && accessible(self.maze_typ(past)) {
                        dirok[idx] = dir;
                        idx += 1;
                        idx2 += 1;
                    }
                }
                if idx2 >= 3 && idx > 0 {
                    let dir = dirok[self.rn2(idx as u32) as usize];
                    self.set_maze_typ(mz_move((x, y), dir), typ);
                }
            }
        }
    }

    /// C `create_maze(corrwid, wallthick, rmdeadends)`: a maze with corridors `corrwid` wide
    /// and walls `wallthick` thick, each by chance for -1.
    // C: mkmaze.c create_maze
    pub fn create_maze(&mut self, corrwid: i32, wallthick: i32, rmdeadends: bool) {
        let corrwid = match corrwid {
            -1 => self.rnd(4) as i32,
            wide => wide,
        };
        let wallthick = match wallthick {
            -1 => self.rnd(4) as i32 - corrwid,
            thick => thick,
        };
        let (wallthick, corrwid) = (wallthick.clamp(1, 5), corrwid.clamp(1, 5));
        let scale = corrwid + wallthick;
        let small = MazeMax {
            x: X_MAZE_MAX / scale * 2,
            y: Y_MAZE_MAX / scale * 2,
        };
        self.maze_grid(small);
        let mm = self.maze0xy(small);
        self.walkfrom_within(mm, 0, small);
        if rmdeadends {
            self.maze_remove_deadends(self.maze_floor(), small);
        }
        // scale maze up if needed
        if scale > 2 {
            self.scale_maze(small, corrwid, wallthick);
        }
    }

    /// `create_maze`'s start: rock, with a grid of walls unless the maze is of corridors.
    // C: mkmaze.c create_maze
    fn maze_grid(&mut self, max: MazeMax) {
        let corrmaze = self.level.flags.corrmaze;
        let past = i32::from(!corrmaze);
        for x in 2..max.x + past {
            for y in 2..max.y + past {
                let cell = corrmaze || (x % 2 != 0 && y % 2 != 0);
                self.set_maze_typ((x, y), if cell { STONE } else { HWALL });
            }
        }
    }

    /// `create_maze`'s end: each column and row of the small maze as wide as it shall be.
    // C: mkmaze.c create_maze
    fn scale_maze(&mut self, small: MazeMax, corrwid: i32, wallthick: i32) {
        // back up the existing smaller maze
        let mut tmpmap = vec![[STONE; ROWNO]; COLNO];
        for x in 1..X_MAZE_MAX {
            for y in 1..Y_MAZE_MAX {
                tmpmap[x as usize][y as usize] = self.maze_typ((x, y));
            }
        }
        let wide = |at: i32, last: i32| match at {
            _ if at % 2 != 0 => corrwid,
            _ if at == 2 || at == last => 1,
            _ => wallthick,
        };
        let (mut rx, mut x) = (2, 2);
        while rx < X_MAZE_MAX {
            let mx = wide(x, small.x);
            let (mut ry, mut y) = (2, 2);
            while ry < Y_MAZE_MAX {
                let my = wide(y, small.y);
                for dx in (0..mx).filter(|dx| rx + dx < X_MAZE_MAX) {
                    for dy in (0..my).filter(|dy| ry + dy < Y_MAZE_MAX) {
                        self.set_maze_typ((rx + dx, ry + dy), tmpmap[x as usize][y as usize]);
                    }
                }
                ry += my;
                y += 1;
            }
            rx += mx;
            x += 1;
        }
    }

    /// C `mazexy(&cc)`: a random place in the corridors of the maze, so that nothing is made
    /// in moats, bunkers or walls.
    ///
    /// # Panics
    ///
    /// As C's `panic`: the level has no such place.
    // C: mkmaze.c mazexy
    pub fn mazexy(&mut self, cc: &mut Coord) {
        let allowedtyp = self.maze_floor();
        for _ in 0..100 {
            let x = self.rnd(X_MAZE_MAX as u32) as usize;
            let y = self.rnd(Y_MAZE_MAX as u32) as usize;
            if self.maze_typ((x as i32, y as i32)) == allowedtyp {
                *cc = Coord::new_unchecked(x, y);
                return;
            }
        }
        // 100 random attempts failed; systematically try every possibility
        for x in 1..=X_MAZE_MAX {
            for y in 1..=Y_MAZE_MAX {
                if self.maze_typ((x, y)) == allowedtyp {
                    *cc = Coord::new_unchecked(x as usize, y as usize);
                    return;
                }
            }
        }
        panic!("mazexy: can't find a place!");
    }

    /// C `pick_vibrasquare_location()`: where the stairs down to the Sanctum will be made, far
    /// enough from the edge of the map for all that comes with them, and from the up stairs.
    // C: mkmaze.c pick_vibrasquare_location
    pub fn pick_vibrasquare_location(&mut self) {
        const MAZE_MIN: i32 = 2;
        const INVPOS_X_MARGIN: i32 = 6 - 2;
        const INVPOS_Y_MARGIN: i32 = 5 - 2;
        const INVPOS_DISTANCE: u32 = 11;
        let x_range = X_MAZE_MAX - MAZE_MIN - 2 * INVPOS_X_MARGIN - 1;
        let y_range = Y_MAZE_MAX - MAZE_MIN - 2 * INVPOS_Y_MARGIN - 1;
        self.vibrating_square = None; // occupied() => invocation_pos()
        let stway = self.stairway_find_dir(true);
        let mut trycnt = 0;
        let at = loop {
            let x = self.rn1(x_range as u32, MAZE_MIN + INVPOS_X_MARGIN + 1);
            let y = self.rn1(y_range as u32, MAZE_MIN + INVPOS_Y_MARGIN + 1);
            let at = Coord::new_unchecked(x as usize, y as usize);
            // we don't want it to be too near the stairs, nor to be on a spot that's already
            // in use (wall|trap)
            trycnt += 1;
            let Some(stway) = stway.filter(|_| trycnt <= 1000) else {
                break at;
            };
            let (dx, dy) = (x - i32::from(stway.sx), y - i32::from(stway.sy));
            let direct = dx == 0 || dy == 0 || dx.abs() == dy.abs();
            let near = dx.abs().max(dy.abs()) as u32 <= INVPOS_DISTANCE;
            // C's SPACE_POS
            let space = self.maze_typ((x, y)) > DOOR;
            if !direct && !near && space && !self.occupied(at) {
                break at;
            }
        };
        self.vibrating_square = Some(at);
    }
}

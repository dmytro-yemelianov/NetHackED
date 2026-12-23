//! C `mkmaze.c`: the walls of a level cut free of the rock and joined to each other.

use nethacked_types::{Coord, Tile, COLNO, ROWNO};

use super::region::within_bounded_area;
use crate::monmove::isok;
use crate::splev::RegionArea;
use crate::vault::typ::{is_stwall, is_wall, DBWALL};
use crate::world::SimulationWorld;

/// C `gb.bughack.inarea` when nothing is kept (decl.c:228).
const NO_BUGHACK: RegionArea = RegionArea {
    x1: COLNO as i32,
    y1: ROWNO as i32,
    x2: 0,
    y2: 0,
};

/// C `STONE` to `CROSSWALL` (rm.h:56-63), `TUWALL` to `TRWALL` (rm.h:64-67), by the
/// directions a wall goes on in: north 8, south 4, east 2, west 1. C's 0 stands for a wall
/// alone, which is left as it is.
// C: mkmaze.c fix_wall_spines
const SPINE_ARRAY: [Tile; 16] = {
    use nethacked_types::WallType::*;
    const fn w(typ: nethacked_types::WallType) -> Tile {
        Tile::Wall { typ }
    }
    [
        w(Vertical),
        w(Horizontal),
        w(Horizontal),
        w(Horizontal),
        w(Vertical),
        w(TrCorner),
        w(TlCorner),
        w(TdWall),
        w(Vertical),
        w(BrCorner),
        w(BlCorner),
        w(TuWall),
        w(Vertical),
        w(TlWall),
        w(TrWall),
        w(CrossWall),
    ]
};

/// Whether a wall's spine goes on by `(dx, dy)`: there is a wall, and it is not a corridor of
/// walls. `locale` tells which squares round the wall are walls or rock.
// C: mkmaze.c extend_spine
fn extend_spine(locale: &[[bool; 3]; 3], wall_there: bool, dx: i32, dy: i32) -> bool {
    let (nx, ny) = ((1 + dx) as usize, (1 + dy) as usize);
    let formed = if dx != 0 {
        // east and west, and the diagonals
        locale[1][0] && locale[1][2] && locale[nx][0] && locale[nx][2]
    } else {
        locale[0][1] && locale[2][1] && locale[0][ny] && locale[2][ny]
    };
    wall_there && !formed
}

/// Every square of the area, column by column.
fn area_squares(a: RegionArea) -> impl Iterator<Item = (i32, i32)> {
    (a.x1..=a.x2).flat_map(move |x| (a.y1..=a.y2).map(move |y| (x, y)))
}

/// C's `panic` for an area that is no part of the map.
fn check_bounds(who: &str, a: &RegionArea) {
    let bad = a.x1 < 0 || a.x2 >= COLNO as i32 || a.x1 > a.x2;
    let bad = bad || a.y1 < 0 || a.y2 >= ROWNO as i32 || a.y1 > a.y2;
    let RegionArea { x1, y1, x2, y2 } = a;
    assert!(!bad, "{who}: bad bounds ({x1},{y1}) to ({x2},{y2})");
}

impl SimulationWorld {
    /// C `levl[x][y].typ` of a square of the map.
    fn wall_typ(&self, x: i32, y: i32) -> i8 {
        let at = Coord::new_unchecked(x as usize, y as usize);
        self.level.get_tile(at).typ() as i8
    }

    /// Whether the spine of a wall can join `x, y`.
    // C: mkmaze.c iswall
    fn iswall(&self, x: i32, y: i32) -> bool {
        isok(x, y).is_some_and(|c| {
            matches!(
                self.level.get_tile(c),
                Tile::Wall { .. }
                    | Tile::DrawbridgeWall
                    | Tile::Door { .. }
                    | Tile::LavaWall
                    | Tile::Water
                    | Tile::SecretDoor { .. }
                    | Tile::IronBars
            )
        })
    }

    /// As [`Self::iswall`], or stone; off the map is stone.
    // C: mkmaze.c iswall_or_stone
    fn iswall_or_stone(&self, x: i32, y: i32) -> bool {
        isok(x, y).is_none_or(|c| *self.level.get_tile(c) == Tile::Stone) || self.iswall(x, y)
    }

    /// Off the map, a wall or rock.
    // C: mkmaze.c is_solid
    fn is_solid(&self, x: i32, y: i32) -> bool {
        isok(x, y).is_none_or(|c| is_stwall(self.level.get_tile(c).typ() as i8))
    }

    /// The walls of the area with nothing but walls and rock round them are rock.
    // C: mkmaze.c wall_cleanup
    fn wall_cleanup(&mut self, area: RegionArea, bughack: &RegionArea) {
        check_bounds("wall_cleanup", &area);
        for (x, y) in area_squares(area) {
            let typ = self.wall_typ(x, y);
            if within_bounded_area(x, y, bughack) || !is_wall(typ) || typ == DBWALL {
                continue;
            }
            let solid = |dx: i32| (-1..=1).all(|dy| self.is_solid(x + dx, y + dy));
            if solid(-1) && solid(0) && solid(1) {
                let at = Coord::new_unchecked(x as usize, y as usize);
                self.level.set_tile(at, Tile::Stone);
            }
        }
    }

    /// Every wall of the area gets the shape that joins it to the walls beside it. In
    /// `bughack` rock is no wall: Baalzebub's legs stay apart.
    // C: mkmaze.c fix_wall_spines
    fn fix_wall_spines_but(&mut self, area: RegionArea, bughack: &RegionArea) {
        check_bounds("wall_extends", &area);
        for (x, y) in area_squares(area) {
            let typ = self.wall_typ(x, y);
            if !is_wall(typ) || typ == DBWALL {
                continue;
            }
            let legs = within_bounded_area(x, y, bughack);
            let mut locale = [[false; 3]; 3];
            for (dx, column) in (-1..=1).zip(&mut locale) {
                for (dy, solid) in (-1..=1).zip(column) {
                    *solid = match legs {
                        true => self.iswall(x + dx, y + dy),
                        false => self.iswall_or_stone(x + dx, y + dy),
                    };
                }
            }
            let bits = [(0, -1), (0, 1), (1, 0), (-1, 0)]
                .iter()
                .fold(0, |b, (dx, dy)| {
                    let wall_there = self.iswall(x + dx, y + dy);
                    b << 1 | usize::from(extend_spine(&locale, wall_there, *dx, *dy))
                });
            // a wall that stands free keeps its typ
            if bits != 0 {
                let at = Coord::new_unchecked(x as usize, y as usize);
                self.level.set_tile(at, SPINE_ARRAY[bits].clone());
            }
        }
    }

    /// C `fix_wall_spines(x1, y1, x2, y2)`.
    // C: mkmaze.c fix_wall_spines
    pub fn fix_wall_spines(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        self.fix_wall_spines_but(RegionArea { x1, y1, x2, y2 }, &NO_BUGHACK);
    }

    /// C `wallification(x1, y1, x2, y2)`.
    // C: mkmaze.c wallification
    pub fn wallification(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        self.wallification_but(RegionArea { x1, y1, x2, y2 }, &NO_BUGHACK);
    }

    /// `wallification` with C's `gb.bughack.inarea` set to `bughack`.
    // C: mkmaze.c wallification
    pub(super) fn wallification_but(&mut self, area: RegionArea, bughack: &RegionArea) {
        self.wall_cleanup(area, bughack);
        self.fix_wall_spines_but(area, bughack);
    }
}

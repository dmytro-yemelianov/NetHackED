//! C `mkmap.c` `flood_fill_rm`: the squares of one region get its room's number.

use nethacked_dungeon::room::{NO_ROOM, SHARED};
use nethacked_types::{Coord, COLNO};

use crate::monmove::isok;
use crate::vault::typ::{is_room, is_wall, DOOR};
use crate::world::SimulationWorld;

/// C `WIDTH` (mkmap.c).
pub(super) const WIDTH: i32 = COLNO as i32 - 2;
/// C `SDOOR` (rm.h:70).
const SDOOR: i8 = 14;

/// What C's floods leave in `gm.min_rx`, `gm.min_ry`, `gm.max_rx`, `gm.max_ry` and
/// `gn.n_loc_filled`, which the caller sets before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flooded {
    pub min_rx: i32,
    pub min_ry: i32,
    pub max_rx: i32,
    pub max_ry: i32,
    pub n_loc_filled: i32,
}

impl Flooded {
    /// The bounds as add_room takes them.
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        (self.min_rx, self.min_ry, self.max_rx, self.max_ry)
    }
}

/// What every step of one flood has in common.
#[derive(Clone, Copy)]
struct Flood {
    rmno: u8,
    lit: bool,
    anyroom: bool,
}

impl SimulationWorld {
    /// Every square reached from `sx, sy` through squares of its type gets the room number
    /// `rmno` and the light; with `anyroom` the walls and doors round them too, as edges.
    // C: mkmap.c flood_fill_rm
    pub fn flood_fill_rm(
        &mut self,
        sx: i32,
        sy: i32,
        rmno: i32,
        lit: bool,
        anyroom: bool,
    ) -> Flooded {
        let mut found = Flooded {
            min_rx: sx,
            min_ry: sy,
            max_rx: sx,
            max_ry: sy,
            n_loc_filled: 0,
        };
        let rmno = rmno as u8;
        self.flood_row((sx, sy), Flood { rmno, lit, anyroom }, &mut found);
        found
    }

    /// One call of C's: the row of `sx, sy`, then the rows above and below it.
    // C: mkmap.c flood_fill_rm
    fn flood_row(&mut self, (mut sx, sy): (i32, i32), flood: Flood, found: &mut Flooded) {
        let fg_typ = self.map_typ(sx, sy);
        // back to the leftmost square; with `anyroom` that may be one of another type
        while sx > 0
            && (if flood.anyroom {
                is_room(self.map_typ(sx, sy))
            } else {
                self.map_typ(sx, sy) == fg_typ
            })
            && self.level.roomno(at(sx, sy)) != flood.rmno
        {
            sx -= 1;
        }
        sx += 1; // compensate for the extra decrement
        found.min_rx = found.min_rx.min(sx);
        found.min_ry = found.min_ry.min(sy);
        let mut i = sx;
        while i <= WIDTH && self.map_typ(i, sy) == fg_typ {
            self.level.sq.entry(at(i, sy)).or_default().roomno = flood.rmno;
            self.level.set_lit(at(i, sy), flood.lit);
            if flood.anyroom {
                self.flood_edges(i, sy, i == sx, flood);
            }
            found.n_loc_filled += 1;
            i += 1;
        }
        let nx = i;
        for row in [sy - 1, sy + 1] {
            if isok(sx, row).is_some() {
                self.flood_beside((sx, nx), row, fg_typ, flood, found);
            }
        }
        if nx > found.max_rx {
            found.max_rx = nx - 1; // nx is just past the valid region
        }
        found.max_ry = found.max_ry.max(sy);
    }

    /// The flood goes on from the squares of `row` that touch the columns `sx` to `nx - 1`.
    // C: mkmap.c flood_fill_rm
    fn flood_beside(
        &mut self,
        (sx, nx): (i32, i32),
        row: i32,
        fg_typ: i8,
        flood: Flood,
        found: &mut Flooded,
    ) {
        for i in sx..nx {
            if self.map_typ(i, row) == fg_typ {
                if self.level.roomno(at(i, row)) != flood.rmno {
                    self.flood_row((i, row), flood, found);
                }
                continue;
            }
            for (x, inside) in [(i - 1, i > sx), (i + 1, i < nx - 1)] {
                if (inside || isok(x, row).is_some())
                    && self.map_typ(x, row) == fg_typ
                    && self.level.roomno(at(x, row)) != flood.rmno
                {
                    self.flood_row((x, row), flood, found);
                }
            }
        }
    }

    /// The walls and doors round the square are an edge of the room, or are shared.
    // C: mkmap.c flood_fill_rm
    fn flood_edges(&mut self, i: i32, sy: i32, first: bool, flood: Flood) {
        for ii in i - i32::from(first)..=i + 1 {
            for jj in sy - 1..=sy + 1 {
                let Some(c) = isok(ii, jj) else {
                    continue;
                };
                let typ = self.map_typ(ii, jj);
                if !is_wall(typ) && typ != DOOR && typ != SDOOR {
                    continue;
                }
                let sq = self.level.sq.entry(c).or_default();
                sq.edge = true;
                if sq.roomno == NO_ROOM {
                    sq.roomno = flood.rmno;
                } else if sq.roomno != flood.rmno {
                    sq.roomno = SHARED;
                }
                if flood.lit {
                    self.level.set_lit(c, true);
                }
            }
        }
    }

    /// C `levl[x][y].typ` of a square of the map.
    pub(super) fn map_typ(&self, x: i32, y: i32) -> i8 {
        self.level.get_tile(at(x, y)).typ() as i8
    }
}

/// The `Coord` of C's `x, y` on the map.
pub(super) fn at(x: i32, y: i32) -> Coord {
    Coord::new_unchecked(x as usize, y as usize)
}

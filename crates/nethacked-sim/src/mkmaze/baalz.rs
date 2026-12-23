//! C `mkmaze.c` `baalz_fixup`: Baalzebub's lair, which depicts a level-sized beetle.

use nethacked_dungeon::W_NONDIGGABLE;
use nethacked_types::{Tile, WallType, COLNO, ROWNO};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::mtravel::RLOC_NOMSG;
use crate::splev::lua::location::square;
use crate::splev::RegionArea;
use crate::world::SimulationWorld;

const COLS: i32 = COLNO as i32;
const ROWS: i32 = ROWNO as i32;

/// A pool's place while there is none.
const NO_POOL: (i32, i32) = (COLS, ROWS);

impl SimulationWorld {
    fn nondiggable(&self, x: i32, y: i32) -> bool {
        square(x, y).is_some_and(|c| self.level.wall_info(c) & W_NONDIGGABLE != 0)
    }

    fn make_diggable(&mut self, x: i32, y: i32) {
        if let Some(c) = isok(x, y) {
            let info = self.level.wall_info(c) & !W_NONDIGGABLE;
            self.level.set_wall_info(c, info);
        }
    }

    /// The part of the level within its outermost squares that can't be dug: the insect and
    /// the rooms.
    // C: mkmaze.c baalz_fixup
    fn insect_area(&self) -> RegionArea {
        // the first and the last such square of a row or a column of `n`, a step inwards
        let bounds = |n: i32, nondiggable: &dyn Fn(i32) -> bool| {
            let (mut low, mut last) = (n, 0);
            for at in (0..n).filter(|&at| nondiggable(at)) {
                if last == 0 {
                    low = at + 1;
                }
                last = at;
            }
            (low, if last > low { last } else { n } - 1)
        };
        let (x1, x2) = bounds(COLS, &|x| self.nondiggable(x, ROWS / 2));
        let (y1, y2) = bounds(ROWS, &|y| self.nondiggable(x1, y));
        RegionArea { x1, y1, x2, y2 }
    }

    /// The legs are walls within solid rock: plain `wallification` would clear them away.
    ///
    /// Assumes `corrmaze`, or the legs are gone already.
    // C: mkmaze.c baalz_fixup
    pub(super) fn baalz_fixup(&mut self, events: &mut Vec<GameEvent>) {
        let inarea = self.insect_area();
        // two pools mark where special post-wallify fix-ups are needed
        let (mut first, mut second) = (NO_POOL, (0, 0));
        for x in inarea.x1..=inarea.x2 {
            for y in inarea.y1..=inarea.y2 {
                let Some(c) = square(x, y) else { continue };
                match self.level.get_tile(c) {
                    Tile::Pool => {
                        self.level.set_tile(c, Tile::HWALL);
                        if first.0 == COLS {
                            first = (x, y);
                        } else {
                            second = (x, y);
                        }
                    }
                    Tile::IronBars => self.open_before_eye(x, y),
                    _ => {}
                }
            }
        }
        let around = RegionArea {
            x1: (inarea.x1 - 2).max(1),
            y1: (inarea.y1 - 2).max(0),
            x2: (inarea.x2 + 2).min(COLS - 1),
            y2: (inarea.y2 + 2).min(ROWS - 1),
        };
        self.wallification_but(around, &inarea);
        use WallType::{BlCorner, BrCorner, TdWall, TlCorner, TrCorner, TuWall};
        self.part_legs(first, 1, TuWall, (BrCorner, BlCorner), events);
        self.part_legs(second, -1, TdWall, (TrCorner, TlCorner), events);
    }

    /// Novelty effect; allowing digging in front of 'eyes'.
    // C: mkmaze.c baalz_fixup
    fn open_before_eye(&mut self, x: i32, y: i32) {
        for dx in [-1, 1] {
            if isok(x + dx, y).is_some() && self.nondiggable(x + dx, y) {
                self.make_diggable(x + dx, y);
                self.make_diggable(x + 2 * dx, y);
                return;
            }
        }
    }

    /// The first joint of the rear-most legs gets a bogus extra connection to the room area,
    /// producing unwanted rectangles; change back to separated legs.
    // C: mkmaze.c baalz_fixup
    fn part_legs(
        &mut self,
        (x, y): (i32, i32),
        dy: i32,
        joined: WallType,
        (from_left, from_right): (WallType, WallType),
        events: &mut Vec<GameEvent>,
    ) {
        let (Some(joint), Some(next)) = (isok(x, y), isok(x, y + dy)) else {
            return;
        };
        let typ = match self.level.get_tile(joint) {
            Tile::Wall {
                typ: WallType::TlWall,
            } => from_left,
            Tile::Wall {
                typ: WallType::TrWall,
            } => from_right,
            _ => return,
        };
        if *self.level.get_tile(next) != (Tile::Wall { typ: joined }) {
            return;
        }
        self.level.set_tile(joint, Tile::Wall { typ });
        self.level.set_tile(next, Tile::HWALL);
        if let Some(mtmp) = self.m_at(joint) {
            // something at temporary pool...; C's RLOC_ERR only complains
            self.rloc(mtmp, RLOC_NOMSG, events);
        }
    }
}

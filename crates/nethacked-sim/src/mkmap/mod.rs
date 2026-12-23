//! C `mkmap.c`: the caves of `des.level_init`.

use nethacked_dungeon::room::NO_ROOM;
use nethacked_types::{Coord, Tile, COLNO, ROWNO};

use crate::splev::lua::mapchr::{tile_of_typ, LAVAPOOL};
use crate::splev::LevInit;
use crate::vault::typ::{is_obstructed, is_wall, TREE};
use crate::world::SimulationWorld;

mod drawbridge;
mod flood;
mod join;

pub use flood::Flooded;
use flood::{at, MAP_WIDTH};

/// C `HEIGHT` (mkmap.c).
const HEIGHT: i32 = ROWNO as i32 - 1;
/// C `N_P1_ITER`, `N_P2_ITER` and `N_P3_ITER` (mkmap.c): how often each pass runs.
const N_P1_ITER: u32 = 1;
const N_P2_ITER: u32 = 1;
const N_P3_ITER: u32 = 2;

/// The squares C's passes go over, in its order.
fn inner() -> impl Iterator<Item = (i32, i32)> {
    (2..=MAP_WIDTH).flat_map(|x| (1..HEIGHT).map(move |y| (x, y)))
}

/// Every square of the map, in C's order.
fn all() -> impl Iterator<Item = Coord> {
    (1..COLNO).flat_map(|x| (0..ROWNO).map(move |y| Coord::new_unchecked(x, y)))
}

impl SimulationWorld {
    /// C `levl[x][y].typ = typ`.
    fn put_typ(&mut self, x: i32, y: i32, typ: i8) {
        self.level
            .set_tile(at(x, y), tile_of_typ(typ).unwrap_or(Tile::Stone));
    }

    // C: mkmap.c init_map
    fn init_map(&mut self, bg_typ: i8) {
        for c in all() {
            if let Some(sq) = self.level.sq.get_mut(&c) {
                sq.roomno = NO_ROOM;
            }
            self.put_typ(c.x as i32, c.y as i32, bg_typ);
            self.level.set_lit(c, false);
        }
    }

    // C: mkmap.c init_fill
    fn init_fill(&mut self, bg_typ: i8, fg_typ: i8) {
        let limit = (MAP_WIDTH * HEIGHT * 2) / 5;
        let mut count = 0;
        while count < limit {
            let x = self.rn1(MAP_WIDTH as u32 - 1, 2);
            let y = self.rnd(HEIGHT as u32 - 1) as i32;
            if self.map_typ(x, y) == bg_typ {
                self.put_typ(x, y, fg_typ);
                count += 1;
            }
        }
    }

    // C: mkmap.c get_map
    fn get_map(&self, col: i32, row: i32, bg_typ: i8) -> i8 {
        if col <= 0 || row < 0 || col > MAP_WIDTH || row >= HEIGHT {
            return bg_typ;
        }
        self.map_typ(col, row)
    }

    /// How many of the eight squares round `x, y` are `fg_typ`.
    // C: mkmap.c pass_one, pass_two, pass_three
    fn fg_round(&self, x: i32, y: i32, bg_typ: i8, fg_typ: i8) -> usize {
        let round = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy)));
        round
            .filter(|d| *d != (0, 0))
            .filter(|(dx, dy)| self.get_map(x + dx, y + dy, bg_typ) == fg_typ)
            .count()
    }

    // C: mkmap.c pass_one
    fn pass_one(&mut self, bg_typ: i8, fg_typ: i8) {
        for (x, y) in inner() {
            match self.fg_round(x, y, bg_typ, fg_typ) {
                0..=2 => self.put_typ(x, y, bg_typ),
                5.. => self.put_typ(x, y, fg_typ),
                _ => {}
            }
        }
    }

    /// The squares whose count of `fg_typ` round them `dies` become `bg_typ`, all at once.
    // C: mkmap.c pass_two, pass_three
    fn pass_at_once(&mut self, bg_typ: i8, fg_typ: i8, dies: fn(usize) -> bool) {
        let dead: Vec<_> = inner()
            .filter(|&(x, y)| dies(self.fg_round(x, y, bg_typ, fg_typ)))
            .collect();
        for (x, y) in dead {
            self.put_typ(x, y, bg_typ);
        }
    }

    // C: mkmap.c pass_two
    fn pass_two(&mut self, bg_typ: i8, fg_typ: i8) {
        self.pass_at_once(bg_typ, fg_typ, |count| count == 5);
    }

    // C: mkmap.c pass_three
    fn pass_three(&mut self, bg_typ: i8, fg_typ: i8) {
        self.pass_at_once(bg_typ, fg_typ, |count| count < 3);
    }

    // C: mkmap.c finish_map
    fn finish_map(&mut self, fg_typ: i8, bg_typ: i8, lit: bool, walled: bool, icedpools: bool) {
        if walled {
            self.wallify_map(1, 0, COLNO as i32 - 1, ROWNO as i32 - 1);
        }
        if lit {
            for c in all() {
                let typ = self.level.get_tile(c).typ() as i8;
                if (!is_obstructed(fg_typ) && typ == fg_typ)
                    || (!is_obstructed(bg_typ) && typ == bg_typ)
                    || (bg_typ == TREE && typ == bg_typ)
                    || (walled && is_wall(typ))
                {
                    self.level.set_lit(c, true);
                }
            }
            for room in &mut self.level.rooms {
                *room = room.with_dark(false);
            }
        }
        // light lava even if everything's otherwise unlit; ice might be frozen pool rather
        // than frozen moat
        for c in all() {
            let tile = self.level.get_tile(c);
            if tile.typ() as i8 == LAVAPOOL {
                self.level.set_lit(c, true);
            } else if tile.is_ice() {
                let was_moat = !icedpools;
                self.level.set_tile(c, Tile::Ice { was_moat });
            }
        }
    }

    // C: mkmap.c mkmap
    pub fn mkmap(&mut self, init_lev: &LevInit) {
        let (bg_typ, fg_typ) = (init_lev.bg, init_lev.fg);
        let (join, walled) = (init_lev.joined, init_lev.walled != 0);
        let lit = self.litstate_rnd(init_lev.lit.into());
        self.init_map(bg_typ);
        self.init_fill(bg_typ, fg_typ);
        for _ in 0..N_P1_ITER {
            self.pass_one(bg_typ, fg_typ);
        }
        for _ in 0..N_P2_ITER {
            self.pass_two(bg_typ, fg_typ);
        }
        if init_lev.smoothed {
            for _ in 0..N_P3_ITER {
                self.pass_three(bg_typ, fg_typ);
            }
        }
        if join {
            self.join_map(bg_typ, fg_typ);
        }
        self.finish_map(fg_typ, bg_typ, lit, walled, init_lev.icedpools);
        // a walled, joined level is cavernous, not mazelike -dlc
        if walled && join {
            self.level.flags.is_maze_lev = false;
            self.level.flags.is_cavernous_lev = true;
        }
    }
}

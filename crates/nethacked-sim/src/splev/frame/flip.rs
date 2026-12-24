//! C `sp_lev.c` `flip_level`: a level turned upside down, left to right, or both.

use nethacked_dungeon::region::NhRect;
use nethacked_dungeon::Rect;
use nethacked_types::{Coord, TrapRecord, TrapType, TrapVl, COLNO, ROWNO};

use crate::mtravel::is_pit;
use crate::splev::making::RegionArea;
use crate::world::SimulationWorld;

/// C `swapbits(val, bita, bitb)`.
// C: hacklib.c swapbits
pub(super) fn swapbits(val: u8, bita: u8, bitb: u8) -> u8 {
    let tmp = ((val >> bita) & 1) ^ ((val >> bitb) & 1);
    val ^ ((tmp << bita) | (tmp << bitb))
}

/// C's `flp`, `minx`, `miny`, `maxx` and `maxy`: which ways, and the part of the level.
#[derive(Debug, Clone, Copy)]
pub(super) struct Flip {
    flp: i32,
    pub minx: i32,
    pub miny: i32,
    pub maxx: i32,
    pub maxy: i32,
}

impl Flip {
    /// Top and bottom change places.
    pub fn vertical(&self) -> bool {
        self.flp & 1 != 0
    }

    /// Left and right change places.
    pub fn horizontal(&self) -> bool {
        self.flp & 2 != 0
    }

    // C: sp_lev.c inFlipArea
    pub fn in_area(&self, x: i32, y: i32) -> bool {
        (self.minx..=self.maxx).contains(&x) && (self.miny..=self.maxy).contains(&y)
    }

    /// Where a square goes, in the area or not.
    // C: sp_lev.c FlipX, FlipY
    pub fn xy(&self, x: i32, y: i32) -> (i32, i32) {
        let x = if self.horizontal() {
            self.maxx - x + self.minx
        } else {
            x
        };
        let y = if self.vertical() {
            self.maxy - y + self.miny
        } else {
            y
        };
        (x, y)
    }

    /// The same of a square that C flips without a look at the area.
    fn any(&self, c: Coord) -> Coord {
        let (x, y) = self.xy(c.x as i32, c.y as i32);
        Coord::new_unchecked(x.max(0) as usize, y.max(0) as usize)
    }

    /// Where a square of the area goes; one outside stays.
    pub fn coord(&self, c: Coord) -> Coord {
        if !self.in_area(c.x as i32, c.y as i32) {
            return c;
        }
        let (x, y) = self.xy(c.x as i32, c.y as i32);
        Coord::new_unchecked(x as usize, y as usize)
    }

    /// The same of two numbers; an `x` of 0 is no place.
    // C: sp_lev.c Flip_coord
    pub fn place(&self, x: &mut i16, y: &mut i16) {
        if *x != 0 && self.in_area((*x).into(), (*y).into()) {
            let (nx, ny) = self.xy((*x).into(), (*y).into());
            (*x, *y) = (nx as i16, ny as i16);
        }
    }

    /// A rectangle, its corners in order again.
    fn corners(&self, a: (i32, i32), b: (i32, i32)) -> [i32; 4] {
        let ((x1, y1), (x2, y2)) = (self.xy(a.0, a.1), self.xy(b.0, b.1));
        [x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2)]
    }

    fn corners16(&self, lo: (&mut i16, &mut i16), hi: (&mut i16, &mut i16)) {
        let (a, b) = (
            ((*lo.0).into(), (*lo.1).into()),
            ((*hi.0).into(), (*hi.1).into()),
        );
        let [lx, ly, hx, hy] = self.corners(a, b).map(|n| n as i16);
        (*lo.0, *lo.1, *hi.0, *hi.1) = (lx, ly, hx, hy);
    }

    fn nhrect(&self, r: &mut NhRect) {
        self.corners16((&mut r.lx, &mut r.ly), (&mut r.hx, &mut r.hy));
    }

    fn region_area(&self, r: &mut RegionArea) {
        [r.x1, r.y1, r.x2, r.y2] = self.corners((r.x1, r.y1), (r.x2, r.y2));
    }

    /// A room: the engine's has its walls in it, so its walls are what C's corners go to and
    /// one beyond.
    fn room(&self, r: &mut Rect) {
        let to = |x: usize, y: usize| (x as i32, y as i32);
        let corners = self.corners(to(r.x1, r.y1), to(r.x2, r.y2));
        [r.x1, r.y1, r.x2, r.y2] = corners.map(|n| n.max(0) as usize);
    }

    /// A trap with what it aims at.
    fn trap(&self, ttmp: &mut TrapRecord) {
        if !self.in_area(ttmp.coord.x as i32, ttmp.coord.y as i32) {
            return;
        }
        ttmp.coord = self.coord(ttmp.coord);
        let ttyp = ttmp.trap_type;
        if ttyp == TrapType::RollingBoulder {
            ttmp.launch = ttmp.launch.map(|c| self.any(c));
            if let TrapVl::Launch2(launch2) = &mut ttmp.vl {
                *launch2 = self.any(*launch2);
            }
        }
        if let TrapVl::Conjoined(sides) = &mut ttmp.vl {
            // C turns the bits by both ways for each of the two: flipped both ways, they are
            // as they were
            let once = self.vertical() != self.horizontal();
            if is_pit(ttyp) && *sides != 0 && once {
                *sides = self.encoded_dir_bits(*sides);
            }
        }
    }

    /// Transposes encoded directions, a bit for each of `xdir[]` and `ydir[]`.
    // C: sp_lev.c flip_encoded_dir_bits
    fn encoded_dir_bits(&self, mut val: u8) -> u8 {
        if self.vertical() {
            val = swapbits(val, 1, 7);
            val = swapbits(val, 2, 6);
            val = swapbits(val, 3, 5);
        }
        if self.horizontal() {
            val = swapbits(val, 1, 3);
            val = swapbits(val, 0, 4);
            val = swapbits(val, 7, 5);
        }
        val
    }
}

impl SimulationWorld {
    /// The ways to flip and the part of the level that is not empty.
    // C: sp_lev.c flip_level
    fn flip_area(&self, flp: i32) -> Flip {
        let e = self.get_level_extends();
        Flip {
            flp,
            minx: e.left.max(1),
            miny: e.top.max(0),
            maxx: e.right.min(COLNO as i32 - 1),
            maxy: e.bottom.min(ROWNO as i32 - 1),
        }
    }

    /// Flips the level top to bottom (`flp & 1`), left to right (`flp & 2`) or both. `extras`
    /// is for a level in play, with the hero on it; a level in the making has none.
    // C: sp_lev.c flip_level
    pub fn flip_level(&mut self, flp: i32, extras: bool) {
        if flp & 3 == 0 {
            return;
        }
        let flip = self.flip_area(flp);
        let ball_moves = extras && self.ball_partly_flipped(&flip);
        if ball_moves {
            self.unplacebc(&mut Vec::new()); // display and undetected monsters alone
        }
        self.flip_stairs(&flip);
        self.level.traps.values_mut().for_each(|t| flip.trap(t));
        self.flip_objects(&flip);
        self.flip_monsters(&flip, extras);
        self.flip_engravings(&flip);
        self.flip_regions(&flip);
        self.flip_rooms(&flip);
        self.flip_map(&flip);
        self.object_timers.move_spots(|c| flip.any(c));
        for ez in &mut self.level.exclusion_zones {
            flip.corners16((&mut ez.lx, &mut ez.ly), (&mut ez.hx, &mut ez.hy));
        }
        if extras {
            self.flip_hero(&flip);
            if ball_moves {
                self.placebc(&mut Vec::new());
            }
        }
        self.fix_wall_spines(1, 0, COLNO as i32 - 1, ROWNO as i32 - 1);
        if extras {
            self.set_wall_state();
            // after the wall spines: flips seenv and wall joins
            self.flip_visuals(&flip);
        }
        // C's vision_reset: the level's `revision` has changed
    }

    /// Flips the level by chance each way that `flp` allows.
    // C: sp_lev.c flip_level_rnd
    pub fn flip_level_rnd(&mut self, flp: i32, extras: bool) {
        let mut c = 0;
        if flp & 1 != 0 && self.rn2(2) != 0 {
            c |= 1;
        }
        if flp & 2 != 0 && self.rn2(2) != 0 {
            c |= 2;
        }
        if c != 0 {
            self.flip_level(c, extras);
        }
    }

    // C: sp_lev.c flip_level, stairs and ladders
    fn flip_stairs(&mut self, flip: &Flip) {
        let level = &mut self.level;
        let (up, down) = (level.stairs_up, level.stairs_down);
        for stway in &mut level.stairs {
            let old = Coord::new_unchecked(stway.sx as usize, stway.sy as usize);
            let (x, y) = flip.xy(stway.sx.into(), stway.sy.into());
            (stway.sx, stway.sy) = (x as i16, y as i16);
            // the engine's own places of the main stairs
            if old == up {
                level.stairs_up = flip.any(old);
            }
            if old == down {
                level.stairs_down = flip.any(old);
            }
        }
    }

    // C: sp_lev.c flip_level, engravings
    fn flip_engravings(&mut self, flip: &Flip) {
        let old = std::mem::take(&mut self.level.engravings);
        let moved = old.into_iter().map(|(c, engr)| (flip.any(c), engr));
        self.level.engravings = moved.collect();
    }

    /// The regions of arrival, and the clouds and force fields.
    // C: sp_lev.c flip_level, level (teleport) regions and regions
    fn flip_regions(&mut self, flip: &Flip) {
        for lregion in &mut self.making_mut().lregions {
            flip.region_area(&mut lregion.inarea);
            flip.region_area(&mut lregion.delarea);
        }
        for region in &mut self.level.regions {
            flip.nhrect(&mut region.bounding_box);
            region.rects.iter_mut().for_each(|r| flip.nhrect(r));
        }
    }

    /// The rooms, the subrooms of each (C leaves the subrooms of a subroom), and the doors.
    // C: sp_lev.c flip_level, rooms and doors
    fn flip_rooms(&mut self, flip: &Flip) {
        let level = &mut self.level;
        for sroom in &mut level.rooms {
            flip.room(&mut sroom.rect);
            for &i in &sroom.sbrooms[..sroom.nsubrooms as usize] {
                if let Some(rroom) = level.subrooms.get_mut(i as usize) {
                    flip.room(&mut rroom.rect);
                }
            }
        }
        for door in &mut level.doors {
            *door = flip.coord(*door);
        }
    }
}

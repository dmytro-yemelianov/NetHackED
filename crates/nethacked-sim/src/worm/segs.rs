//! The table of a long worm's segments (C worm.c): a slot, a new tail, the
//! tail's end, the tail thrown away, taken off and put back on the map, and
//! the table of a level the hero leaves.

use nethacked_arena::ActorId;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_types::{BranchId, Coord, Direction};

use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

/// C `wx == 0`: a segment that is not on the map.
pub(super) const OFF_MAP: Coord = Coord::new_unchecked(0, 0);

/// C `xdir[]`, `ydir[]` (decl.c:77-78): the eight directions in C's order.
pub(crate) const C_DIRS: [Direction; 8] = [
    Direction::West,
    Direction::NorthWest,
    Direction::North,
    Direction::NorthEast,
    Direction::East,
    Direction::SouthEast,
    Direction::South,
    Direction::SouthWest,
];

/// C `create_worm_tail(num_segs)`: a chain of `num_segs + 1` segments off
/// the map, `None` for no segment.
// C: worm.c create_worm_tail
fn create_worm_tail(num_segs: u32) -> Option<Vec<Coord>> {
    if num_segs == 0 {
        return None;
    }
    Some(vec![OFF_MAP; num_segs as usize + 1])
}

/// C `toss_wsegs(curr, display_update)`: the segments leave the table. They
/// were the grid's (`remove_monster`), and the map is drawn every step
/// (`newsym`).
// C: worm.c toss_wsegs
pub(super) fn toss_wsegs(curr: Vec<Coord>, _display_update: bool) {
    drop(curr);
}

impl SimulationWorld {
    /// C `get_wormno()`: the first free slot of the table, from 1 (slot 0 is
    /// never used); 0 when the level is full of worms, and the worm grows no
    /// tail.
    // C: worm.c get_wormno
    pub fn get_wormno(&self) -> u8 {
        let free = (1..self.worms.segments.len()).find(|&n| self.worms.segments[n].is_empty());
        free.map_or(0, |n| n as u8)
    }

    /// C `initworm(worm, wseg_count)`: the chain of slot `worm->wormno`,
    /// `wseg_count` segments off the map and the one under the head.
    // C: worm.c initworm
    pub fn initworm(&mut self, worm: ActorId, wseg_count: u32) {
        let wnum = usize::from(self.arena.actors[worm].mon.wormno);
        let mut segs = create_worm_tail(wseg_count).unwrap_or_else(|| vec![OFF_MAP]);
        segs[0] = self.arena.actors[worm].coord;
        self.worms.segments[wnum] = segs;
        self.worms.growtime[wnum] = 0;
    }

    /// A long worm being made or changed into takes a free slot of the table
    /// (`worm->wormno = get_wormno()`) and, when there is one, a tail of
    /// `rn2(5)` segments off the map, or none if `!allowtail`. Whether it
    /// got a slot.
    // C: makemon.c makemon, mon.c newcham
    pub(crate) fn new_worm_tail(&mut self, worm: ActorId, allowtail: bool) -> bool {
        let wormno = self.get_wormno();
        self.arena.actors[worm].mon.wormno = wormno;
        if wormno == 0 {
            return false;
        }
        let count = if allowtail { self.rn2(5) } else { 0 };
        self.initworm(worm, count);
        true
    }

    /// A monster arriving on the level: a long worm takes a free slot of the
    /// table and a tail of as many segments as `wormno` held while it was
    /// away; any other has none. `rloc_to` places the tail.
    // C: dog.c mon_arrive
    pub(crate) fn worm_arrives(&mut self, mon: ActorId) {
        let num_segs = u32::from(self.arena.actors[mon].mon.wormno);
        // baby long worms have no tail so don't use is_longworm()
        let long = self.mdat(mon).is_some_and(|d| d.id == Some(M::LONG_WORM));
        let wormno = if long { self.get_wormno() } else { 0 };
        self.arena.actors[mon].mon.wormno = wormno;
        if wormno != 0 {
            self.initworm(mon, num_segs);
        }
    }

    /// C `shrink_worm(wnum)`: the end of the tail goes.
    // C: worm.c shrink_worm
    pub(super) fn shrink_worm(&mut self, wnum: usize) {
        let segs = &mut self.worms.segments[wnum];
        if segs.len() <= 1 {
            return; // no tail
        }
        let seg = segs.pop();
        toss_wsegs(seg.into_iter().collect(), true);
    }

    /// C `count_wsegs(mtmp)`: the segments of the tail, the head's own not
    /// counted.
    // C: worm.c count_wsegs
    pub fn count_wsegs(&self, mtmp: ActorId) -> i32 {
        let wnum = usize::from(self.arena.actors[mtmp].mon.wormno);
        if wnum == 0 {
            return 0;
        }
        self.worms.segments[wnum].len().saturating_sub(1) as i32
    }

    /// C `wormgone(worm)`: the tail goes and the slot is free; the worm stays
    /// a long worm that neither grows nor shrinks. C also takes the head off
    /// the map, and each caller puts it back or lets it go: the engine's head
    /// keeps its square.
    // C: worm.c wormgone
    pub fn wormgone(&mut self, worm: ActorId) {
        // C impossible() for wormno 0, and runs to completion
        let wnum = usize::from(std::mem::take(&mut self.arena.actors[worm].mon.wormno));
        toss_wsegs(std::mem::take(&mut self.worms.segments[wnum]), true);
        self.worms.growtime[wnum] = 0;
        // a long worm made by a polymorph zap is polymorph-proof no longer
        if self.mdat(worm).is_some_and(|d| d.id == Some(M::LONG_WORM)) {
            self.arena.actors[worm].mon.mcorpsenm = None; // NON_PM
        }
    }

    /// C `remove_worm(worm)`: the worm's segments leave the map and stay in
    /// the table, at column 0 (`remove_monster`, `newsym`: the table is the
    /// grid).
    // C: worm.c remove_worm
    pub fn remove_worm(&mut self, worm: ActorId) {
        let wnum = usize::from(self.arena.actors[worm].mon.wormno);
        for seg in self.worms.segments[wnum].iter_mut().rev() {
            *seg = OFF_MAP;
        }
    }

    /// C `place_wsegs(worm, oldworm)`: the tail is `worm`'s on the map, and
    /// the head's own segment is under its head. The table is the grid, so
    /// the tail's squares pass from `oldworm` with the chain (C's
    /// `impossible()` checks of the grid have nothing to check).
    // C: worm.c place_wsegs
    pub(crate) fn place_wsegs(&mut self, worm: ActorId, _oldworm: Option<ActorId>) {
        let wnum = usize::from(self.arena.actors[worm].mon.wormno);
        let at = self.arena.actors[worm].coord;
        if let Some(head) = self.worms.segments[wnum].first_mut() {
            *head = at;
        }
    }

    /// C `place_worm_tail_randomly(worm, x, y)`: the head's segment at `at`,
    /// then each segment next to the one before, by `rnd_nextto_goodpos`; the
    /// rest goes where there is no room (`toss_wsegs(curr, FALSE)`).
    // C: worm.c place_worm_tail_randomly
    pub fn place_worm_tail_randomly(&mut self, worm: ActorId, at: Coord) {
        let wnum = usize::from(self.arena.actors[worm].mon.wormno);
        let n = self.worms.segments[wnum].len();
        if wnum != 0 && n == 0 {
            return; // C impossible(): wormno is set without a tail
        }
        if n == 1 {
            // single segment, co-located with the worm (C impossible() if it
            // is elsewhere on the map)
            self.worms.segments[wnum][0] = self.arena.actors[worm].coord;
            return;
        }
        let old = std::mem::replace(&mut self.worms.segments[wnum], vec![at]);
        let mut o = at;
        for (i, _) in old.iter().enumerate().skip(1) {
            let Some(c) = self.rnd_nextto_goodpos(o, worm) else {
                // truncate because there is no place for the rest of it
                toss_wsegs(old[i..].to_vec(), false);
                break;
            };
            self.worms.segments[wnum].push(c); // place_worm_seg; newsym
            o = c;
        }
    }

    /// The eight directions, shuffled as `rnd_nextto_goodpos` does.
    // C: trap.c rnd_nextto_goodpos
    pub(crate) fn shuffled_dirs(&mut self) -> [usize; 8] {
        let mut dirs: [usize; 8] = std::array::from_fn(|i| i);
        for i in (1..=dirs.len()).rev() {
            let j = self.rn2(i as u32) as usize;
            dirs.swap(j, i - 1);
        }
        dirs
    }

    /// C `rnd_nextto_goodpos(&x, &y, mtmp)` for a monster: a good place for
    /// `mon` next to `at`, the eight directions shuffled first.
    /// The hero's crawl_destination is terrain/drown.rs's.
    // C: trap.c rnd_nextto_goodpos
    pub(crate) fn rnd_nextto_goodpos(&mut self, at: Coord, mon: ActorId) -> Option<Coord> {
        for d in self.shuffled_dirs() {
            let (dx, dy) = C_DIRS[d].delta();
            let (nx, ny) = (at.x as isize + dx, at.y as isize + dy);
            if nx < 0 || ny < 0 {
                continue; // goodpos includes an isok() check
            }
            let c = Coord::new_unchecked(nx as usize, ny as usize);
            if self.goodpos_mon(c, mon, MmFlags::NONE) {
                return Some(c);
            }
        }
        None
    }

    /// C `flip_worm_segs_vertical(worm, miny, maxy)`.
    // C: worm.c flip_worm_segs_vertical
    pub fn flip_worm_segs_vertical(&mut self, worm: ActorId, miny: isize, maxy: isize) {
        let wnum = usize::from(self.arena.actors[worm].mon.wormno);
        for seg in &mut self.worms.segments[wnum] {
            seg.y = (maxy - seg.y as isize + miny).max(0) as usize;
        }
    }

    /// C `flip_worm_segs_horizontal(worm, minx, maxx)`.
    // C: worm.c flip_worm_segs_horizontal
    pub fn flip_worm_segs_horizontal(&mut self, worm: ActorId, minx: isize, maxx: isize) {
        let wnum = usize::from(self.arena.actors[worm].mon.wormno);
        for seg in &mut self.worms.segments[wnum] {
            seg.x = (maxx - seg.x as isize + minx).max(0) as usize;
        }
    }

    /// The table of the level the hero leaves goes with it (C `save_worm`
    /// in `savelev`, GR9-4).
    // C: worm.c save_worm
    pub(crate) fn store_worms(&mut self, key: (BranchId, usize)) {
        let worms = std::mem::take(&mut self.worms);
        match self.stored_worms.iter_mut().find(|(k, _)| *k == key) {
            Some(stored) => stored.1 = worms,
            None => self.stored_worms.push((key, worms)),
        }
    }

    /// The table of the level she comes to, empty for a new level (C
    /// `rest_worm` in `getlev`).
    // C: worm.c rest_worm
    pub(crate) fn restore_worms(&mut self, key: (BranchId, usize)) {
        let at = self.stored_worms.iter().position(|(k, _)| *k == key);
        self.worms = at
            .map(|i| self.stored_worms.remove(i).1)
            .unwrap_or_default();
    }
}

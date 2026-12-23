//! C `stairs.c` (the stairways of a level and the hero put on them) and the stairs of
//! `mklev.c`: `mkstairs`, `generate_stairs`, `place_branch` and `Is_branchlev`.

use nethacked_arena::DLevel;
use nethacked_dungeon::room::rtype::{OROOM, THEMEROOM};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Tile};

use crate::dungeon::{branch_level, Branch, BranchType};
use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// One end of a branch as `place_branch` makes it.
struct BranchEnds {
    portal: bool,
    make_stairs: bool,
    /// The other end.
    dest: DLevel,
    goes_up: bool,
}

impl BranchEnds {
    /// The up stairs of the first level, by which the engine's hero leaves the dungeon.
    fn leaves_the_dungeon(&self) -> bool {
        self.dest.dnum == BranchId::ElementalPlanes as i16
    }
}

/// Where a stairway is.
pub(crate) fn coord_of(s: &Stairway) -> Coord {
    Coord::new_unchecked(s.sx as usize, s.sy as usize)
}

impl SimulationWorld {
    /// C `Is_branchlev(lev)`: the branch with an end on level `lev`.
    // C: dungeon.c Is_branchlev
    #[allow(non_snake_case)]
    pub fn Is_branchlev(&self, lev: DLevel) -> Option<Branch> {
        self.dungeon.branch_at(lev).copied()
    }

    /// C `mkstairs(x, y, up, croom, force)`: stairs up or down at `at`, unless the level is
    /// the end of its dungeon that way.
    // C: mklev.c mkstairs
    pub fn mkstairs(&mut self, at: Coord, up: bool, _croom: usize, force: bool) {
        if at.x == 0 || crate::monmove::isok(at.x as i32, at.y as i32).is_none() {
            return; // C's impossible: a bogus stair attempt
        }
        if force {
            self.level.set_tile(at, Tile::Room);
        }
        // C's impossible when the square is not floor, corridor or ice; it goes on
        let end = if up {
            1
        } else {
            self.dunlevs_in_dungeon(self.current_branch)
        };
        if self.dunlev() == end {
            return;
        }
        let uz = self.u_uz();
        let dest = DLevel {
            dnum: uz.dnum,
            dlevel: uz.dlevel + if up { -1 } else { 1 },
        };
        self.stairway_add(at, up, false, dest);
        self.set_levltyp(at, Tile::Stairs { up });
        if up {
            self.level.stairs_up = at;
        } else {
            self.level.stairs_down = at;
        }
    }

    /// C `place_branch(br, x, y)`: the stairs of branch `br` at `at`, or with `at` at x 0
    /// in a room by chance; once a level.
    // C: mklev.c place_branch
    pub fn place_branch(&mut self, br: Option<Branch>, at: Coord) {
        let Some(br) = br else {
            return;
        };
        if self.mklev_globals.made_branch {
            return;
        }
        let at = if at.x == 0 {
            self.find_branch_room()
        } else {
            let _ = self.pos_to_room(at);
            at
        };
        let ends = self.branch_ends(&br);
        if ends.portal {
            // not modelled: iflags.debug_fuzzer, whose portals lead back (M8)
            self.mkportal(at.x as i32, at.y as i32, ends.dest.dnum, ends.dest.dlevel);
        } else if ends.make_stairs {
            self.stairway_add(at, ends.goes_up, false, ends.dest);
            self.set_levltyp(at, Self::branch_tile(&ends));
            // the only way up from a first level, the only way down from a last one
            if ends.goes_up && self.dunlev() == 1 {
                self.level.stairs_up = at;
            } else if !ends.goes_up && self.dunlev() == self.dunlevs_in_dungeon(self.current_branch)
            {
                self.level.stairs_down = at;
            }
        }
        // true even without stairs: there is one branch per level, and what failed once is
        // going to fail again on the next call
        self.mklev_globals.made_branch = true;
    }

    /// What `place_branch` makes of the end of `br` on this level.
    // C: mklev.c place_branch
    fn branch_ends(&self, br: &Branch) -> BranchEnds {
        let on_end1 = br.end1 == self.u_uz();
        let no_stairs = match on_end1 {
            true => BranchType::NoEnd1,
            false => BranchType::NoEnd2,
        };
        BranchEnds {
            portal: br.typ == BranchType::Portal,
            make_stairs: br.typ != no_stairs,
            dest: if on_end1 { br.end2 } else { br.end1 },
            goes_up: br.end1_up == on_end1,
        }
    }

    /// The engine's tile of a branch's stairs (C's `STAIRS` with `ladder`).
    fn branch_tile(ends: &BranchEnds) -> Tile {
        let up = ends.goes_up;
        if ends.leaves_the_dungeon() {
            return Tile::Stairs { up };
        }
        let (branch, level) = branch_level(ends.dest);
        Tile::BranchStairs { branch, level, up }
    }

    /// C `find_branch_room(&m)`: a free square of a room for a branch's stairs, or on a level
    /// without rooms a place in its maze.
    // C: mklev.c find_branch_room
    fn find_branch_room(&mut self) -> Coord {
        let Some(croom) = self.generate_stairs_find_room() else {
            return self.place_in_maze(); // no room at all
        };
        let room = self.level.rooms[croom];
        // C's impossible("Can't place branch!") keeps the last square tried
        self.somexyspace_last(&room).1
    }

    /// C `pos_to_room(x, y)`: the room `at` is in, walls included.
    // C: mklev.c pos_to_room
    fn pos_to_room(&self, at: Coord) -> Option<usize> {
        (0..self.level.rooms.len()).find(|&i| self.inside_room(i, at))
    }

    /// C `generate_stairs()`: the down stairs but on the last level, the up stairs but on the
    /// first, each in a room by chance.
    // C: mklev.c generate_stairs
    pub(crate) fn generate_stairs(&mut self) {
        for up in [false, true] {
            let skip = if up {
                self.depth == 1
            } else {
                self.is_botlevel()
            };
            if skip {
                continue;
            }
            // C panics when there is no room
            let croom = self
                .generate_stairs_find_room()
                .expect("generate_stairs: no room");
            let room = self.level.rooms[croom];
            let pos = match self.somexyspace(&room) {
                Some(c) => c,
                None => {
                    let x = self.somex(&room);
                    let y = self.somey(&room);
                    Coord::new_unchecked(x as usize, y as usize)
                }
            };
            self.mkstairs(pos, up, croom, false);
        }
    }

    /// C `generate_stairs_find_room()`: a room by chance among the best for stairs: joined,
    /// with no stairs and ordinary first, then less and less so.
    // C: mklev.c generate_stairs_find_room
    fn generate_stairs_find_room(&mut self) -> Option<usize> {
        let nroom = self.level.rooms.len();
        if nroom == 0 {
            return None;
        }
        for phase in (0..=2).rev() {
            let good: Vec<usize> = (0..nroom)
                .filter(|&i| self.generate_stairs_room_good(i, phase))
                .collect();
            if !good.is_empty() {
                let pick = self.rn2(good.len() as u32) as usize;
                return Some(good[pick]);
            }
        }
        Some(self.rn2(nroom as u32) as usize)
    }

    /// C `generate_stairs_room_good(croom, phase)`.
    // C: mklev.c generate_stairs_room_good
    fn generate_stairs_room_good(&self, croom: usize, phase: i32) -> bool {
        let room = &self.level.rooms[croom];
        (room.needjoining || phase < 0)
            && ((!self.has_dnstairs(croom) && !self.has_upstairs(croom)) || phase < 1)
            && (room.rtype == OROOM || (phase < 2 && room.rtype == THEMEROOM))
    }

    /// C `has_dnstairs(sroom)`: stairs down in room `croom` or its walls.
    // C: mkroom.c has_dnstairs
    pub(crate) fn has_dnstairs(&self, croom: usize) -> bool {
        let stairs = &self.level.stairs;
        stairs
            .iter()
            .any(|s| !s.up && self.inside_room(croom, coord_of(s)))
    }

    /// C `has_upstairs(sroom)`: stairs up in room `croom` or its walls.
    // C: mkroom.c has_upstairs
    pub(crate) fn has_upstairs(&self, croom: usize) -> bool {
        let stairs = &self.level.stairs;
        stairs
            .iter()
            .any(|s| s.up && self.inside_room(croom, coord_of(s)))
    }
}

impl SimulationWorld {
    /// C `stairway_add(x, y, up, isladder, dest)`: a stairway first in the level's list.
    // C: stairs.c stairway_add
    pub fn stairway_add(&mut self, at: Coord, up: bool, isladder: bool, dest: DLevel) {
        let s = Stairway {
            sx: at.x as i16,
            sy: at.y as i16,
            tolev: (dest.dnum, dest.dlevel),
            up,
            isladder,
            u_traversed: false,
        };
        self.level.stairs.insert(0, s);
    }

    /// C `stairway_find(fromdlev)`: the stairway to level `fromdlev`.
    // C: stairs.c stairway_find
    pub fn stairway_find(&self, fromdlev: DLevel) -> Option<Stairway> {
        let to = (fromdlev.dnum, fromdlev.dlevel);
        self.level.stairs.iter().find(|s| s.tolev == to).copied()
    }

    /// C `stairway_at(x, y)`: the stairway on the square.
    // C: stairs.c stairway_at
    pub fn stairway_at(&self, at: Coord) -> Option<Stairway> {
        let here = |s: &&Stairway| (s.sx as usize, s.sy as usize) == (at.x, at.y);
        self.level.stairs.iter().find(here).copied()
    }

    /// C `stairway_find_from(fromdlev, isladder)`: the stairs, or the ladder, to level
    /// `fromdlev`.
    // C: stairs.c stairway_find_from
    pub fn stairway_find_from(&self, fromdlev: DLevel, isladder: bool) -> Option<Stairway> {
        let to = (fromdlev.dnum, fromdlev.dlevel);
        let from = |s: &&Stairway| s.tolev == to && s.isladder == isladder;
        self.level.stairs.iter().find(from).copied()
    }

    /// C `stairway_find_type_dir(isladder, up)`: the first stairs, or ladder, that way.
    // C: stairs.c stairway_find_type_dir
    pub fn stairway_find_type_dir(&self, isladder: bool, up: bool) -> Option<Stairway> {
        let of = |s: &&Stairway| s.isladder == isladder && s.up == up;
        self.level.stairs.iter().find(of).copied()
    }

    /// C `stairway_find_dir(up)`: the first stairway up, or down.
    // C: stairs.c stairway_find_dir
    pub fn stairway_find_dir(&self, up: bool) -> Option<Stairway> {
        self.level.stairs.iter().find(|s| s.up == up).copied()
    }

    /// C `stairway_find_special_dir(up)`: the first stairway into another dungeon that goes
    /// the other way.
    // C: stairs.c stairway_find_special_dir
    pub fn stairway_find_special_dir(&self, up: bool) -> Option<Stairway> {
        let dnum = self.u_uz().dnum;
        let special = |s: &&Stairway| s.tolev.0 != dnum && s.up != up;
        self.level.stairs.iter().find(special).copied()
    }

    /// C `stairway_free_all()`.
    // C: stairs.c stairway_free_all
    pub fn stairway_free_all(&mut self) {
        self.level.stairs.clear();
    }

    /// C `u_on_dnstairs()`: the hero on the down stairs, else on the special ones.
    // C: stairs.c u_on_dnstairs
    pub fn u_on_dnstairs(&mut self, events: &mut Vec<GameEvent>) {
        match self.stairway_find_dir(false) {
            Some(s) => {
                self.u_on_newpos(coord_of(&s));
                self.earth_sense(events);
            }
            None => self.u_on_sstairs(1, events),
        }
    }

    /// C `u_on_sstairs(upflag)`: the hero on the branch stairs, else somewhere by chance.
    // C: stairs.c u_on_sstairs
    pub fn u_on_sstairs(&mut self, upflag: i32, events: &mut Vec<GameEvent>) {
        match self.stairway_find_special_dir(upflag != 0) {
            Some(s) => {
                self.u_on_newpos(coord_of(&s));
                self.earth_sense(events);
            }
            // the line it could say is of a solved Sokoban, which has stairs
            None => self.u_on_rndspot(upflag & 1 != 0, upflag & 2 != 0, events),
        }
    }

    /// C `u_on_upstairs()`: the hero on the up stairs, else on the special ones.
    // C: stairs.c u_on_upstairs
    pub fn u_on_upstairs(&mut self, events: &mut Vec<GameEvent>) {
        match self.stairway_find_dir(true) {
            Some(s) => {
                self.u_on_newpos(coord_of(&s));
                self.earth_sense(events);
            }
            None => self.u_on_sstairs(0, events),
        }
    }
}

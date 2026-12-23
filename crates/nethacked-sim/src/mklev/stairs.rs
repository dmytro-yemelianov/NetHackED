//! C `stairs.c` (the stairways of a level and the hero put on them) and the stairs of
//! `mklev.c`: `mkstairs`, `generate_stairs`, `place_branch` and `Is_branchlev`.

use nethacked_arena::DLevel;
use nethacked_core::branch::branch_entrance_depth;
use nethacked_dungeon::room::rtype::{OROOM, THEMEROOM};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Tile};

use crate::world::SimulationWorld;

/// C `br->type` of a branch (dungeon.h `BR_STAIR`, `BR_NO_END1`, `BR_NO_END2`, `BR_PORTAL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BrType {
    Stair,
    NoEnd1,
    NoEnd2,
}

/// The branches of the engine's Dungeons of Doom as `dungeon.lua` declares them: the branch,
/// its type, and whether its stairs on the Dungeons' side go up (`end1_up`). Each is on the
/// level of its `branch_entrance_depth`.
// not modelled: the dungeon's structure (dungeon.lua, init_dungeons), with the level C draws
// for each branch; the Quest's and Fort Ludios's portals (mkportal); Gehennom's `no_down`
// (BR_NO_END1), whose castle has trap doors: the engine's Dungeons end at depth 5 with stairs
// down into it (M6b)
const DOD_BRANCHES: [(BranchId, BrType, bool); 4] = [
    (BranchId::ElementalPlanes, BrType::NoEnd2, true),
    (BranchId::GnomishMines, BrType::Stair, false),
    (BranchId::Sokoban, BrType::Stair, true),
    (BranchId::Gehennom, BrType::Stair, false),
];

fn coord_of(s: &Stairway) -> Coord {
    Coord::new_unchecked(s.sx as usize, s.sy as usize)
}

impl SimulationWorld {
    /// C `Is_branchlev(lev)`: the branch with an end on level `lev`.
    // C: dungeon.c Is_branchlev
    #[allow(non_snake_case)]
    pub fn Is_branchlev(&self, lev: DLevel) -> Option<BranchId> {
        if let Some(d) = self.made_dungeon() {
            // the engine's callers ask for the dungeon at the branch's other end
            return d.branch_at(lev).map(|br| {
                let other = if br.end1 == lev { br.end2 } else { br.end1 };
                BranchId::ALL[other.dnum as usize]
            });
        }
        // not modelled: on_level with each branch's ends: the engine's table of branches (M6b)
        if lev.dnum != BranchId::DungeonsOfDoom as i16 {
            // not modelled: the ends of the branches in their own dungeons (M6b)
            return None;
        }
        DOD_BRANCHES
            .iter()
            .find(|(br, _, _)| branch_entrance_depth(*br) as i16 == lev.dlevel)
            .map(|(br, _, _)| *br)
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
    pub fn place_branch(&mut self, br: Option<BranchId>, at: Coord) {
        let Some(br) = br else {
            return;
        };
        if self.mklev_globals.made_branch {
            return;
        }
        let at = if at.x == 0 {
            match self.find_branch_room() {
                Some(c) => c,
                None => return,
            }
        } else {
            let _ = self.pos_to_room(at);
            at
        };
        let Some(&(_, kind, end1_up)) = DOD_BRANCHES.iter().find(|(b, _, _)| *b == br) else {
            return; // not modelled: mkportal, a portal's branch (M6b)
        };
        // not modelled: on_level with the branch's ends: the engine's table of branches (M6b)
        let uz = self.u_uz();
        let on_end1 = uz.dnum == BranchId::DungeonsOfDoom as i16
            && uz.dlevel == branch_entrance_depth(br) as i16;
        let (make_stairs, dest) = if on_end1 {
            (
                kind != BrType::NoEnd1,
                DLevel {
                    dnum: br as i16,
                    dlevel: 1,
                },
            )
        } else {
            let depth = branch_entrance_depth(br) as i16;
            (
                kind != BrType::NoEnd2,
                DLevel {
                    dnum: 0,
                    dlevel: depth,
                },
            )
        };
        if make_stairs {
            let goes_up = if on_end1 { end1_up } else { !end1_up };
            self.stairway_add(at, goes_up, false, dest);
            self.set_levltyp(at, self.branch_tile(br, goes_up, on_end1));
            if br == BranchId::ElementalPlanes {
                self.level.stairs_up = at;
            }
        }
        self.mklev_globals.made_branch = true;
    }

    /// The engine's tile of branch `br`'s stairs (C's `STAIRS` with `ladder`).
    fn branch_tile(&self, br: BranchId, goes_up: bool, on_end1: bool) -> Tile {
        let (branch, level) = match on_end1 {
            true => (br, 1),
            false => (BranchId::DungeonsOfDoom, branch_entrance_depth(br)),
        };
        match br {
            // the engine leaves the dungeon by the up stairs of its first level
            BranchId::ElementalPlanes => Tile::Stairs { up: goes_up },
            // not modelled: Sokoban above the level under the Oracle's (M6b): the engine's
            // is entered down from depth 4
            BranchId::Sokoban => Tile::BranchStairs {
                branch,
                level,
                up: !on_end1,
            },
            _ => Tile::BranchStairs {
                branch,
                level,
                up: goes_up,
            },
        }
    }

    /// C `find_branch_room(&m)`: a room for a branch's stairs and a free square of it.
    // C: mklev.c find_branch_room
    fn find_branch_room(&mut self) -> Option<Coord> {
        if self.level.rooms.is_empty() {
            return None; // not modelled: mazexy, a place in a maze (M6c)
        }
        let croom = self.generate_stairs_find_room()?;
        let room = self.level.rooms[croom];
        // C's impossible("Can't place branch!") keeps the last square tried
        Some(self.somexyspace_last(&room).1)
    }

    /// C `pos_to_room(x, y)`: the room `at` is in, walls included.
    // C: mklev.c pos_to_room
    fn pos_to_room(&self, at: Coord) -> Option<usize> {
        (0..self.level.rooms.len()).find(|&i| self.inside_room(i, at))
    }

    /// C `generate_stairs()`: the down stairs but on the last level, the up stairs but on the
    /// first, each in a room by chance.
    // C: mklev.c generate_stairs
    pub(super) fn generate_stairs(&mut self) {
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
    pub fn u_on_dnstairs(&mut self) {
        match self.stairway_find_dir(false) {
            Some(s) => self.u_on_newpos(coord_of(&s)),
            None => self.u_on_sstairs(1),
        }
    }

    /// C `u_on_sstairs(upflag)`: the hero on the branch stairs, else somewhere by chance.
    // C: stairs.c u_on_sstairs
    pub fn u_on_sstairs(&mut self, upflag: i32) {
        match self.stairway_find_special_dir(upflag != 0) {
            Some(s) => self.u_on_newpos(coord_of(&s)),
            // the line it could say is of a solved Sokoban, which has stairs
            None => self.u_on_rndspot(upflag & 1 != 0, &mut Vec::new()),
        }
    }

    /// C `u_on_upstairs()`: the hero on the up stairs, else on the special ones.
    // C: stairs.c u_on_upstairs
    pub fn u_on_upstairs(&mut self) {
        match self.stairway_find_dir(true) {
            Some(s) => self.u_on_newpos(coord_of(&s)),
            None => self.u_on_sstairs(0),
        }
    }
}

//! C `mklev.c`'s level: `mklev`, `makelevel`, `clear_level_structures`,
//! `level_finalize_topology` and `mklev_sanity_check`; and `engrave.c`'s `make_engr_at`.

use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_dungeon::DungeonLevel;
use nethacked_types::{BranchId, Coord, Tile, COLNO, ROWNO};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::splev::lua::State;
use crate::world::MklevGlobals;
use crate::world::SimulationWorld;

/// C `DUST` (engrave.h): an engraving in the dust.
pub(crate) const DUST: i32 = 1;
/// C `N_ENGRAVE` (engrave.h): the kinds of engraving, and one.
const N_ENGRAVE: u32 = 6;

/// The engine's medium of C's `engr_type`.
// not modelled: an engraving in blood (ENGR_BLOOD) (M7)
fn engr_medium(e_type: i32) -> EngravingMedium {
    match e_type {
        2 => EngravingMedium::Carved(0),
        3 => EngravingMedium::Burned,
        4 => EngravingMedium::Marked(0),
        6 => EngravingMedium::Headstone,
        _ => EngravingMedium::Dust(0),
    }
}

impl SimulationWorld {
    /// C `mklev()`: a new level, made while `in_mklev` is set.
    // not modelled: reseed_random of the core and display RNGs, init_mapseen (M8)
    // C: mklev.c mklev
    pub fn mklev(&mut self, events: &mut Vec<GameEvent>) {
        // C's getbones draws rn2(3), then finds no bones file
        // not modelled: getlev's deltrap of a portal without its branch, on a bones level (M8)
        // not modelled: getbones, the bones of another game (M8)
        let _ = self.rn2(3);
        self.in_mklev = true;
        self.makelevel(events);
        self.level_finalize_topology();
    }

    /// C `makelevel()`: the special level at this place, a dungeon's own or filling level, a
    /// maze, or else the ordinary level of rooms and corridors; then what fills each special
    /// room, and what the themed rooms left to do.
    // not modelled: the level's Lua callback, nh.callback("enter_level") of the tutorial (M8)
    // C: mklev.c makelevel
    fn makelevel(&mut self, events: &mut Vec<GameEvent>) {
        self.oinit();
        self.clear_level_structures();
        let themes = match self.maze_of_level() {
            Some(proto) => {
                self.makemaz(&proto, events);
                None
            }
            None => self.make_ordinary_level(events),
        };
        for i in 0..self.level.rooms.len() {
            self.fill_special_room(i, events);
        }
        self.themerooms_post_level_generate(themes, events);
    }

    /// `makelevel`'s choice (mklev.c:1266-1292): the name it gives to `makemaz`, or `None` for
    /// a level of rooms.
    // C: mklev.c makelevel
    fn maze_of_level(&mut self) -> Option<String> {
        let uz = self.u_uz();
        if self.made_dungeon().is_none() {
            let _ = self.rn2(5); // a world with no dungeon still draws for the maze
            return None;
        }
        // check for special levels
        if let Some(slev) = self.Is_special(uz).filter(|_| !self.is_rogue_level()) {
            return Some(slev.proto.clone());
        }
        let d = &self.dungeon;
        let def = d.def(uz);
        if !def.proto.is_empty() {
            return Some(String::new());
        }
        if !def.fill_lvl.is_empty() {
            return Some(def.fill_lvl.clone());
        }
        let top = d.topology;
        if self.In_quest(uz) {
            // C's gu.urole.filecode, with which the locate level is named
            let loca = d.Is_special(top.qlocate_level)?;
            let code = loca.proto.split_once('-').map_or("", |(code, _)| code);
            let half = if uz.dlevel < loca.dlevel.dlevel {
                "a"
            } else {
                "b"
            };
            return Some(format!("{code}-fil{half}"));
        }
        let below_medusa = d.depth(uz) > d.depth(top.medusa_level);
        let maze = def.flags.hellish
            || (self.rn2(5) != 0 && uz.dnum == top.medusa_level.dnum && below_medusa);
        maze.then(String::new)
    }

    /// `makelevel`'s level of rooms (mklev.c:1290-1413), and the state of its themed rooms.
    // C: mklev.c makelevel
    fn make_ordinary_level(&mut self, events: &mut Vec<GameEvent>) -> Option<State> {
        let u_depth = self.cur_depth();
        let rogue = self.is_rogue_level();
        let themes = if rogue {
            self.makeroguerooms(events);
            self.makerogueghost(events);
            None
        } else {
            self.makerooms(events)
        };
        self.sort_rooms();
        self.generate_stairs();
        let branchp = self.Is_branchlev(self.u_uz());
        if !rogue {
            let mut room_threshold = if branchp.is_some() { 4 } else { 3 };
            self.makecorridors(events);
            self.make_niches(events);
            self.mklev_sanity_check();
            if self.make_vault(events) {
                room_threshold += 1;
            }
            self.mk_special_room(u_depth, room_threshold, events);
        }
        self.place_branch_and_fill(branchp, events);
        themes
    }

    /// `makelevel` from `skip0` (mklev.c:1387-1413): the branch's stairs and what is in each
    /// room.
    // C: mklev.c makelevel
    fn place_branch_and_fill(&mut self, branchp: Option<BranchId>, events: &mut Vec<GameEvent>) {
        let prevstairs = self.level.stairs.len();
        self.place_branch(branchp, Coord::new_unchecked(0, 0));
        let uz = self.u_uz();
        if uz.dnum == 0 && uz.dlevel == 1 && self.level.stairs.len() != prevstairs {
            self.level.stairs[0].u_traversed = true;
        }
        self.fill_rooms(events);
    }

    /// C `clear_level_structures()`: a level of rock with no rooms, doors, stairs or flags.
    // C: mklev.c clear_level_structures
    pub fn clear_level_structures(&mut self) {
        self.clear_regions();
        self.level = DungeonLevel::new_solid(Tile::Stone);
        self.level.flags.temperature = i8::from(self.inhell());
        // unlit: without a grid a level that has no rooms is lit
        self.level.lit = Some(vec![vec![false; ROWNO]; COLNO]);
        self.mklev_globals = MklevGlobals::default();
        self.init_rect();
        // C init_vault
        self.move_ctx.vault_x = -1;
        self.move_ctx.vault_y = -1;
        self.reset_xystart_size();
        self.lev_message = None;
    }

    /// C `level_finalize_topology()`: the level made, its rooms numbered on the map.
    // C: mklev.c level_finalize_topology
    pub(crate) fn level_finalize_topology(&mut self) {
        self.bound_digging();
        self.mineralize(-1, -1, -1, -1, false);
        self.in_mklev = false;
        // a later Lua load for this level counts its coordinates from 0
        let making = self.making_mut();
        (making.xstart, making.ystart) = (0, 0);
        self.level.flags.graveyard |= self.level.flags.has_morgue;
        if !self.level.flags.is_maze_lev {
            for i in 0..self.level.rooms.len() {
                self.topologize(i);
            }
        }
        self.set_wall_state();
        for room in (self.level.rooms.iter_mut()).chain(&mut self.level.subrooms) {
            room.orig_rtype = room.rtype;
        }
    }

    /// C `mklev_sanity_check()`: only with `iflags.sanity_check` or the fuzzer, which the
    /// engine has not.
    // C: mklev.c mklev_sanity_check
    fn mklev_sanity_check(&self) {
        // not modelled: iflags.sanity_check, with chk_okdoor on every square and smeq (M8)
    }

    /// C `make_engr_at(x, y, s, pristine_s, e_time, e_type)`: engraving `s` at `at` in place
    /// of the one there; of a kind by chance for `e_type` 0.
    // not modelled: the pristine text and the time of an engraving (M7)
    // C: engrave.c make_engr_at
    pub fn make_engr_at(
        &mut self,
        at: Coord,
        s: &str,
        _pristine_s: &str,
        _e_time: i64,
        e_type: i32,
    ) {
        if s == "Elbereth" && !self.in_mklev {
            self.exercise(Attr::Wis, true, &mut Vec::new());
        }
        let e_type = match e_type > 0 {
            true => e_type,
            false => self.rnd(N_ENGRAVE - 1) as i32,
        };
        let mut engraving = Engraving::new(s, engr_medium(e_type));
        // an old-style Elbereth, that deters monsters when any objects are present
        engraving.guardobjects = s == "Elbereth" && self.in_mklev;
        self.level.set_engraving(at, engraving);
    }
}

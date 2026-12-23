//! C `mklev.c`'s level: `mklev`, `makelevel`, `clear_level_structures`,
//! `level_finalize_topology` and `mklev_sanity_check`; and `engrave.c`'s `make_engr_at`.

use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_dungeon::DungeonLevel;
use nethacked_types::{BranchId, Coord, Tile, COLNO, ROWNO};

use crate::attributes::Attr;
use crate::events::GameEvent;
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

    /// C `makelevel()`: the ordinary level of rooms and corridors, its special room, its
    /// branch, and what fills each room.
    // C: mklev.c makelevel
    fn makelevel(&mut self, events: &mut Vec<GameEvent>) {
        // not modelled: init_dungeons, when the dungeon is not made yet (M6b)
        self.oinit();
        self.clear_level_structures();
        // not modelled: `Is_special`, `on_level` and `In_quest`: the special levels, a dungeon's
        // proto or fill level and the quest's filler levels, which the engine makes apart (M6b)
        // not modelled: `In_hell`, Gehennom's mazes, which the engine makes apart (M6c)
        let in_hell = self.current_branch == BranchId::Gehennom;
        // C's rn2(5) && u.uz.dnum == medusa_level.dnum && depth(&u.uz) > depth(&medusa_level)
        // not modelled: `on_level` and `depth` of Medusa's level, below the engine's (M6b)
        let below_medusa = !in_hell && {
            let _ = self.rn2(5);
            false
        };
        if in_hell || below_medusa {
            // not modelled: makemaz, a maze (M6c)
        } else {
            self.make_ordinary_level(events);
        }
        for i in 0..self.level.rooms.len() {
            self.fill_special_room(i, events);
        }
        // not modelled: themerooms_post_level_generate and the level's Lua callback (M6b)
    }

    /// `makelevel`'s level of rooms (mklev.c:1290-1413).
    // not modelled: the Rogue level's rooms and ghost, makeroguerooms and makerogueghost (M6b)
    // C: mklev.c makelevel
    fn make_ordinary_level(&mut self, events: &mut Vec<GameEvent>) {
        let u_depth = self.cur_depth();
        self.makerooms();
        self.sort_rooms();
        self.generate_stairs();
        let branchp = self.Is_branchlev(self.u_uz());
        let mut room_threshold = if branchp.is_some() { 4 } else { 3 };
        self.makecorridors(events);
        self.make_niches(events);
        self.mklev_sanity_check();
        if self.make_vault(events) {
            room_threshold += 1;
        }
        self.mk_special_room(u_depth, room_threshold, events);
        self.place_branch_and_fill(branchp, events);
    }

    /// `makelevel` from `skip0` (mklev.c:1387-1413): the branch's stairs and what is in each
    /// room. The replay of a Rogue level comes in here too.
    // C: mklev.c makelevel
    pub(crate) fn place_branch_and_fill(
        &mut self,
        branchp: Option<BranchId>,
        events: &mut Vec<GameEvent>,
    ) {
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
        // not modelled: reset_xystart_size and lev_message of the special levels (G1)
        // not modelled: `In_hell`, the level's temperature (M6c)
        self.clear_regions();
        self.level = DungeonLevel::new_solid(Tile::Stone);
        // without a light grid a level that has no rooms yet would be lit
        self.level.lit = Some(vec![vec![false; ROWNO]; COLNO]);
        self.mklev_globals = MklevGlobals::default();
        self.init_rect();
        // C init_vault
        self.move_ctx.vault_x = -1;
        self.move_ctx.vault_y = -1;
        self.stairway_free_all();
    }

    /// C `level_finalize_topology()`: the level made, its rooms numbered on the map.
    // C: mklev.c level_finalize_topology
    pub(crate) fn level_finalize_topology(&mut self) {
        self.bound_digging();
        self.mineralize(-1, -1, -1, -1, false);
        self.in_mklev = false;
        self.level.flags.graveyard |= self.level.flags.has_morgue;
        for i in 0..self.level.rooms.len() {
            self.topologize(i);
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
    // not modelled: the pristine text and the time of an engraving; an Elbereth made with
    // the level guards its objects (`guardobjects`) (M6b)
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
        self.level
            .set_engraving(at, Engraving::new(s, engr_medium(e_type)));
    }
}

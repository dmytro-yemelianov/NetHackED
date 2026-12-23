//! C `sp_lev.c`: what is done to a whole level. L1's.

use nethacked_lua::{Error, Lua, Value};

use crate::events::GameEvent;
use crate::splev::lua::HostFns;
use crate::world::SimulationWorld;

/// This card's functions of the table `des`, by the name a level file calls them with.
// C: sp_lev.c nhl_functions
pub const DES: HostFns = &[
    ("message", lspo_message),
    ("mineralize", lspo_mineralize),
    ("wallify", lspo_wallify),
    ("reset_level", lspo_reset_level),
    ("finalize_level", lspo_finalize_level),
];

/// C `region` (sp_lev.h).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpRegion {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
    pub rtype: i16,
    pub rlit: i16,
    pub rirreg: i16,
}

impl SimulationWorld {
    // C: sp_lev.c solidify_map
    pub fn solidify_map(&mut self) {
        self.entered_stub("solidify_map");
    }

    // C: sp_lev.c map_cleanup
    pub fn map_cleanup(&mut self) {
        self.entered_stub("map_cleanup");
    }

    // C: sp_lev.c lvlfill_swamp
    pub fn lvlfill_swamp(&mut self, _fg: i8, _bg: i8, _lit: i8) {
        self.entered_stub("lvlfill_swamp");
    }

    // C: sp_lev.c flip_level
    pub fn flip_level(&mut self, _flp: i32, _extras: bool) {
        self.entered_stub("flip_level");
    }

    // C: sp_lev.c flip_level_rnd
    pub fn flip_level_rnd(&mut self, _flp: i32, _extras: bool) {
        self.entered_stub("flip_level_rnd");
    }

    // C: sp_lev.c remove_boundary_syms
    pub fn remove_boundary_syms(&mut self) {
        self.entered_stub("remove_boundary_syms");
    }

    // C: sp_lev.c set_door_orientation
    pub fn set_door_orientation(&mut self, _x: i32, _y: i32) {
        self.entered_stub("set_door_orientation");
    }

    /// `droom` is an index of `svr.rooms`.
    // C: sp_lev.c maybe_add_door
    pub fn maybe_add_door(&mut self, _x: i32, _y: i32, _droom: usize) {
        self.entered_stub("maybe_add_door");
    }

    // C: sp_lev.c link_doors_rooms
    pub fn link_doors_rooms(&mut self) {
        self.entered_stub("link_doors_rooms");
    }

    // C: sp_lev.c light_region
    pub fn light_region(&mut self, _tmpregion: &SpRegion) {
        self.entered_stub("light_region");
    }

    // C: sp_lev.c wallify_map
    pub fn wallify_map(&mut self, _x1: i32, _y1: i32, _x2: i32, _y2: i32) {
        self.entered_stub("wallify_map");
    }

    // C: sp_lev.c fill_empty_maze
    pub fn fill_empty_maze(&mut self) {
        self.entered_stub("fill_empty_maze");
    }

    // C: sp_lev.c ensure_way_out
    pub fn ensure_way_out(&mut self) {
        self.entered_stub("ensure_way_out");
    }

    // C: detect.c premap_detect
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn premap_detect(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("premap_detect");
    }
}

/// C `lspo_message(L)`: `des.message`.
// C: sp_lev.c lspo_message
pub fn lspo_message(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_message");
    Ok(Vec::new())
}

/// C `lspo_mineralize(L)`: `des.mineralize`.
// C: sp_lev.c lspo_mineralize
pub fn lspo_mineralize(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_mineralize");
    Ok(Vec::new())
}

/// C `lspo_wallify(L)`: `des.wallify`.
// C: sp_lev.c lspo_wallify
pub fn lspo_wallify(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_wallify");
    Ok(Vec::new())
}

/// C `lspo_reset_level(L)`: `des.reset_level`.
// C: sp_lev.c lspo_reset_level
pub fn lspo_reset_level(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_reset_level");
    Ok(Vec::new())
}

/// C `lspo_finalize_level(L)`: `des.finalize_level`.
// C: sp_lev.c lspo_finalize_level
pub fn lspo_finalize_level(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_finalize_level");
    Ok(Vec::new())
}

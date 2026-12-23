//! C `sp_lev.c`: the map of a level file and the areas on it. L2's.

use nethacked_lua::{Error, Lua, Value};

use crate::splev::lua::HostFns;
use crate::world::SimulationWorld;

mod fragment;

pub use fragment::MapFragment;

/// This card's functions of the table `des`, by the name a level file calls them with.
// C: sp_lev.c nhl_functions
pub const DES: HostFns = &[
    ("drawbridge", lspo_drawbridge),
    ("exclusion", lspo_exclusion),
    ("gas_cloud", lspo_gas_cloud),
    ("levregion", lspo_levregion),
    ("map", lspo_map),
    ("mazewalk", lspo_mazewalk),
    ("non_diggable", lspo_non_diggable),
    ("non_passwall", lspo_non_passwall),
    ("region", lspo_region),
    ("replace_terrain", lspo_replace_terrain),
    ("teleport_region", lspo_teleport_region),
    ("terrain", lspo_terrain),
    ("wall_property", lspo_wall_property),
];

impl SimulationWorld {
    /// C's numbers of `levl[x][y].typ`.
    // C: sp_lev.c match_maptyps
    pub fn match_maptyps(&self, _typ: i16, _levltyp: i16) -> bool {
        self.entered_stub("match_maptyps");
        false
    }

    /// One `W_*` bit.
    // C: sp_lev.c random_wdir
    pub fn random_wdir(&mut self) -> i32 {
        self.entered_stub("random_wdir");
        0
    }

    // C: sp_lev.c set_floodfillchk_match_under
    pub fn set_floodfillchk_match_under(&mut self, _typ: i16) {
        self.entered_stub("set_floodfillchk_match_under");
    }

    // C: sp_lev.c floodfillchk_match_accessible
    pub fn floodfillchk_match_accessible(&self, _x: i32, _y: i32) -> bool {
        self.entered_stub("floodfillchk_match_accessible");
        false
    }

    /// `arg` is the `typ` to set.
    // C: sp_lev.c sel_set_feature
    pub fn sel_set_feature(&mut self, _x: i32, _y: i32, _arg: i16) {
        self.entered_stub("sel_set_feature");
    }

    /// `croom` is an index of `svr.rooms`.
    // C: sp_lev.c add_doors_to_room
    pub fn add_doors_to_room(&mut self, _croom: usize) {
        self.entered_stub("add_doors_to_room");
    }
}

/// C `lspo_drawbridge(L)`: `des.drawbridge`.
// C: sp_lev.c lspo_drawbridge
pub fn lspo_drawbridge(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_drawbridge");
    Ok(Vec::new())
}

/// C `lspo_exclusion(L)`: `des.exclusion`.
// C: sp_lev.c lspo_exclusion
pub fn lspo_exclusion(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_exclusion");
    Ok(Vec::new())
}

/// C `lspo_gas_cloud(L)`: `des.gas_cloud`.
// C: sp_lev.c lspo_gas_cloud
pub fn lspo_gas_cloud(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_gas_cloud");
    Ok(Vec::new())
}

/// C `lspo_levregion(L)`: `des.levregion`.
// C: sp_lev.c lspo_levregion
pub fn lspo_levregion(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_levregion");
    Ok(Vec::new())
}

/// C `lspo_map(L)`: `des.map`.
// C: sp_lev.c lspo_map
pub fn lspo_map(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_map");
    Ok(Vec::new())
}

/// C `lspo_mazewalk(L)`: `des.mazewalk`.
// C: sp_lev.c lspo_mazewalk
pub fn lspo_mazewalk(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_mazewalk");
    Ok(Vec::new())
}

/// C `lspo_non_diggable(L)`: `des.non_diggable`.
// C: sp_lev.c lspo_non_diggable
pub fn lspo_non_diggable(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_non_diggable");
    Ok(Vec::new())
}

/// C `lspo_non_passwall(L)`: `des.non_passwall`.
// C: sp_lev.c lspo_non_passwall
pub fn lspo_non_passwall(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_non_passwall");
    Ok(Vec::new())
}

/// C `lspo_region(L)`: `des.region`.
// C: sp_lev.c lspo_region
pub fn lspo_region(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_region");
    Ok(Vec::new())
}

/// C `lspo_replace_terrain(L)`: `des.replace_terrain`.
// C: sp_lev.c lspo_replace_terrain
pub fn lspo_replace_terrain(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_replace_terrain");
    Ok(Vec::new())
}

/// C `lspo_teleport_region(L)`: `des.teleport_region`.
// C: sp_lev.c lspo_teleport_region
pub fn lspo_teleport_region(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_teleport_region");
    Ok(Vec::new())
}

/// C `lspo_terrain(L)`: `des.terrain`.
// C: sp_lev.c lspo_terrain
pub fn lspo_terrain(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_terrain");
    Ok(Vec::new())
}

/// C `lspo_wall_property(L)`: `des.wall_property`.
// C: sp_lev.c lspo_wall_property
pub fn lspo_wall_property(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_wall_property");
    Ok(Vec::new())
}

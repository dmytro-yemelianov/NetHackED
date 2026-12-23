//! C `sp_lev.c`: the rooms, doors, stairs and features of a level file. L3's.

use nethacked_dungeon::Room;
use nethacked_lua::{Error, Lua, Value};
use nethacked_types::TrapType;

use crate::splev::lua::HostFns;
use crate::world::SimulationWorld;

mod trapname;

pub use trapname::{get_trapname_bytype, TRAP_TYPES};

/// This card's functions of the table `des`, by the name a level file calls them with.
// C: sp_lev.c nhl_functions
pub const DES: HostFns = &[
    ("altar", lspo_altar),
    ("corridor", lspo_corridor),
    ("door", lspo_door),
    ("engraving", lspo_engraving),
    ("feature", lspo_feature),
    ("grave", lspo_grave),
    ("ladder", lspo_ladder),
    ("random_corridors", lspo_random_corridors),
    ("room", lspo_room),
    ("stair", lspo_stair),
    ("trap", lspo_trap),
];

// C: sp_lev.c get_table_roomtype_opt
pub fn get_table_roomtype_opt(
    _lua: &mut Lua<SimulationWorld>,
    _args: &[Value],
    _name: &str,
    defval: i32,
) -> Result<i32, Error> {
    crate::stubs::entered_stub("get_table_roomtype_opt");
    Ok(defval)
}

/// The table C would push.
// C: sp_lev.c l_push_wid_hei_table
pub fn l_push_wid_hei_table(
    _lua: &mut Lua<SimulationWorld>,
    _wid: i32,
    _hei: i32,
) -> Result<Value, Error> {
    crate::stubs::entered_stub("l_push_wid_hei_table");
    Ok(Value::Nil)
}

/// The table C would push.
// C: sp_lev.c l_push_mkroom_table
pub fn l_push_mkroom_table(_lua: &mut Lua<SimulationWorld>, _tmpr: &Room) -> Result<Value, Error> {
    crate::stubs::entered_stub("l_push_mkroom_table");
    Ok(Value::Nil)
}

impl SimulationWorld {
    // C: sp_lev.c rndtrap
    pub fn rndtrap(&mut self) -> Option<TrapType> {
        self.entered_stub("rndtrap");
        None
    }

    /// C's `coder` is unused there and is `making`'s here.
    // C: sp_lev.c spo_endroom
    pub fn spo_endroom(&mut self) {
        self.entered_stub("spo_endroom");
    }

    // C: sp_lev.c update_croom
    pub fn update_croom(&mut self) {
        self.entered_stub("update_croom");
    }
}

/// C `lspo_altar(L)`: `des.altar`.
// C: sp_lev.c lspo_altar
pub fn lspo_altar(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_altar");
    Ok(Vec::new())
}

/// C `lspo_corridor(L)`: `des.corridor`.
// C: sp_lev.c lspo_corridor
pub fn lspo_corridor(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_corridor");
    Ok(Vec::new())
}

/// C `lspo_door(L)`: `des.door`.
// C: sp_lev.c lspo_door
pub fn lspo_door(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_door");
    Ok(Vec::new())
}

/// C `lspo_engraving(L)`: `des.engraving`.
// C: sp_lev.c lspo_engraving
pub fn lspo_engraving(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_engraving");
    Ok(Vec::new())
}

/// C `lspo_feature(L)`: `des.feature`.
// C: sp_lev.c lspo_feature
pub fn lspo_feature(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_feature");
    Ok(Vec::new())
}

/// C `lspo_grave(L)`: `des.grave`.
// C: sp_lev.c lspo_grave
pub fn lspo_grave(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_grave");
    Ok(Vec::new())
}

/// C `lspo_ladder(L)`: `des.ladder`.
// C: sp_lev.c lspo_ladder
pub fn lspo_ladder(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_ladder");
    Ok(Vec::new())
}

/// C `lspo_random_corridors(L)`: `des.random_corridors`.
// C: sp_lev.c lspo_random_corridors
pub fn lspo_random_corridors(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_random_corridors");
    Ok(Vec::new())
}

/// C `lspo_room(L)`: `des.room`.
// C: sp_lev.c lspo_room
pub fn lspo_room(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_room");
    Ok(Vec::new())
}

/// C `lspo_stair(L)`: `des.stair`.
// C: sp_lev.c lspo_stair
pub fn lspo_stair(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_stair");
    Ok(Vec::new())
}

/// C `lspo_trap(L)`: `des.trap`.
// C: sp_lev.c lspo_trap
pub fn lspo_trap(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_trap");
    Ok(Vec::new())
}

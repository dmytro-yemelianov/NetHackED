//! C `sp_lev.c`: the monsters, objects and gold of a level file. L4's.

use nethacked_data::{ItemClass, ItemKindId};
use nethacked_lua::{Error, Lua, Value};

use crate::splev::lua::HostFns;
use crate::world::SimulationWorld;

/// This card's functions of the table `des`, by the name a level file calls them with.
// C: sp_lev.c nhl_functions
pub const DES: HostFns = &[
    ("monster", lspo_monster),
    ("object", lspo_object),
    ("gold", lspo_gold),
];

// C: sp_lev.c get_table_align
pub fn get_table_align(_lua: &mut Lua<SimulationWorld>, _args: &[Value]) -> Result<u32, Error> {
    crate::stubs::entered_stub("get_table_align");
    Ok(AM_SPLEV_RANDOM)
}

// C: sp_lev.c get_table_objclass
pub fn get_table_objclass(
    _lua: &mut Lua<SimulationWorld>,
    _args: &[Value],
) -> Result<Option<ItemClass>, Error> {
    crate::stubs::entered_stub("get_table_objclass");
    Ok(None)
}

// C: sp_lev.c get_table_objtype
pub fn get_table_objtype(
    _lua: &mut Lua<SimulationWorld>,
    _args: &[Value],
) -> Result<Option<ItemKindId>, Error> {
    crate::stubs::entered_stub("get_table_objtype");
    Ok(None)
}

/// C `AM_SPLEV_RANDOM` (align.h).
pub const AM_SPLEV_RANDOM: u32 = 0x80;

impl SimulationWorld {
    // C: sp_lev.c pm_to_humidity
    pub fn pm_to_humidity(&self, _pm: Option<usize>) -> u32 {
        self.entered_stub("pm_to_humidity");
        DRY
    }

    // C: sp_lev.c sp_amask_to_amask
    pub fn sp_amask_to_amask(&mut self, _sp_amask: u32) -> u32 {
        self.entered_stub("sp_amask_to_amask");
        0
    }
}

/// C `DRY` (sp_lev.h), the first of the humidity flags.
pub const DRY: u32 = 0x1;

/// C `lspo_monster(L)`: `des.monster`.
// C: sp_lev.c lspo_monster
pub fn lspo_monster(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_monster");
    Ok(Vec::new())
}

/// C `lspo_object(L)`: `des.object`.
// C: sp_lev.c lspo_object
pub fn lspo_object(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_object");
    Ok(vec![Value::Nil])
}

/// C `lspo_gold(L)`: `des.gold`.
// C: sp_lev.c lspo_gold
pub fn lspo_gold(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.entered_stub("lspo_gold");
    Ok(Vec::new())
}

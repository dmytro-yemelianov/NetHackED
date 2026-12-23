//! C `sp_lev.c` `nhl_functions[]` and `nhlua.c` `nhl_functions[]`: the tables `des` and `nh`.
//!
//! A card adds a function of `des` in its own module's `DES`; nothing changes here.

use nethacked_lua::{HostFn, Lua};

use super::level::{lspo_level_flags, lspo_level_init};
use crate::splev::{being, frame, map, thing};
use crate::world::SimulationWorld;

/// Functions by the name a file calls them with (C `struct luaL_Reg[]`).
pub type HostFns = &'static [(&'static str, HostFn<SimulationWorld>)];

const DES: HostFns = &[
    ("level_flags", lspo_level_flags),
    ("level_init", lspo_level_init),
];

/// C `lua_newtable`, `luaL_setfuncs` and `lua_setglobal`: the functions as the global `name`.
pub fn register_global(lua: &mut Lua<SimulationWorld>, name: &str, tables: &[HostFns]) {
    let table = lua.new_table();
    for &(function, f) in tables.iter().copied().flatten() {
        lua.register(&table, function, f);
    }
    lua.set_global(name, table);
}

// C: sp_lev.c l_register_des
pub fn l_register_des(lua: &mut Lua<SimulationWorld>) {
    register_global(
        lua,
        "des",
        &[DES, frame::DES, map::DES, thing::DES, being::DES],
    );
}

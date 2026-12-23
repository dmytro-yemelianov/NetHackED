//! The kinds of rooms by the names the level files give them, and what a room's `contents`
//! is told of it.

use nethacked_dungeon::room::rtype::*;
use nethacked_dungeon::Room;
use nethacked_lua::{Error, Lua, Value};

use crate::splev::lua::args::*;
use crate::world::SimulationWorld;

/// C `room_types[]`, in C's order.
// C: sp_lev.c room_types
const ROOM_TYPES: [(&str, i8); 26] = [
    ("ordinary", OROOM),
    ("themed", THEMEROOM),
    ("throne", COURT),
    ("swamp", SWAMP),
    ("vault", VAULT),
    ("beehive", BEEHIVE),
    ("morgue", MORGUE),
    ("barracks", BARRACKS),
    ("zoo", ZOO),
    ("delphi", DELPHI),
    ("temple", TEMPLE),
    ("anthole", ANTHOLE),
    ("cocknest", COCKNEST),
    ("leprehall", LEPREHALL),
    ("shop", SHOPBASE),
    ("armor shop", ARMORSHOP),
    ("scroll shop", SCROLLSHOP),
    ("potion shop", POTIONSHOP),
    ("weapon shop", WEAPONSHOP),
    ("food shop", FOODSHOP),
    ("ring shop", RINGSHOP),
    ("wand shop", WANDSHOP),
    ("tool shop", TOOLSHOP),
    ("book shop", BOOKSHOP),
    ("health food shop", FODDERSHOP),
    ("candle shop", CANDLESHOP),
];

/// C `get_mkroom_name(rtype)`: the level files' name of a type of room.
// not modelled: impossible("get_mkroom_name unknown rtype") (interface, M8)
// C: sp_lev.c get_mkroom_name
pub fn get_mkroom_name(rtype: i8) -> &'static str {
    let row = ROOM_TYPES.iter().find(|row| row.1 == rtype);
    row.map_or("unknown", |row| row.0)
}

/// The type of room the field `name` names; `defval` when it is absent or not known.
// not modelled: impossible("Unknown room type") (interface, M8)
// C: sp_lev.c get_table_roomtype_opt
pub fn get_table_roomtype_opt(
    lua: &mut Lua<SimulationWorld>,
    args: &[Value],
    name: &str,
    defval: i32,
) -> Result<i32, Error> {
    let roomstr = get_table_name_opt(lua, args, name, Some(""))?.unwrap_or_default();
    let mut rows = ROOM_TYPES.iter();
    let row = rows.find(|row| roomstr.eq_ignore_ascii_case(row.0));
    Ok(row.map_or(defval, |row| row.1.into()))
}

/// The table `{ width, height }` C pushes for a map's `contents`.
// C: sp_lev.c l_push_wid_hei_table
pub fn l_push_wid_hei_table(
    lua: &mut Lua<SimulationWorld>,
    wid: i32,
    hei: i32,
) -> Result<Value, Error> {
    let table = lua.new_table();
    nhl_add_table_entry_int(lua, &table, "width", wid.into());
    nhl_add_table_entry_int(lua, &table, "height", hei.into());
    Ok(table)
}

/// The table C pushes for a room's `contents`.
// C: sp_lev.c l_push_mkroom_table
pub fn l_push_mkroom_table(lua: &mut Lua<SimulationWorld>, tmpr: &Room) -> Result<Value, Error> {
    // C's lx, ly, hx and hy: the engine's rooms have their walls in them
    let (lx, ly) = (tmpr.x1 as i32 + 1, tmpr.y1 as i32 + 1);
    let (hx, hy) = (tmpr.x2 as i32 - 1, tmpr.y2 as i32 - 1);
    let table = l_push_wid_hei_table(lua, 1 + hx - lx, 1 + hy - ly)?;
    nhl_add_table_entry_region(lua, &table, "region", [lx, ly, hx, hy]);
    nhl_add_table_entry_bool(lua, &table, "lit", tmpr.rlit != 0);
    nhl_add_table_entry_bool(lua, &table, "irregular", tmpr.irregular);
    nhl_add_table_entry_bool(lua, &table, "needjoining", tmpr.needjoining);
    nhl_add_table_entry_str(lua, &table, "type", Some(get_mkroom_name(tmpr.rtype)));
    Ok(table)
}

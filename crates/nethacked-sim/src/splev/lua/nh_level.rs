//! C `nhlua.c`: what a file reads of the level (`nh.getmap`, `nh.gettrap`, `nh.stairways`) and
//! `nh.flip_level`.

use nethacked_lua::{Error, Value};
use nethacked_types::{Coord, Tile, TrapRecord, TrapVl};

use super::args::{nhl_add_table_entry_bool, nhl_add_table_entry_int, nhl_add_table_entry_str};
use super::args::{nhl_add_table_entry_char, nhl_error};
use super::coord::get_coord;
use super::des::HostFns;
use super::mapchr::splev_typ2chr;
use super::State;
use crate::monmove::isok;
use crate::mtravel::is_pit;
use crate::splev::thing::get_trapname_bytype;
use crate::world::SimulationWorld;

type Ret = Result<Vec<Value>, Error>;

pub(super) const NH: HostFns = &[
    ("getmap", nhl_getmap),
    ("gettrap", nhl_gettrap),
    ("deltrap", nhl_deltrap),
    ("stairways", nhl_stairways),
    ("flip_level", nhl_flip_level),
];

/// `(x, y)`, `({ x = X, y = Y })` or `({ X, Y })`, as the file gives them: not yet those of the
/// level. `None` when the arguments are none of these.
// C: nhlua.c nhl_get_xy_params
pub(in crate::splev) fn nhl_get_xy_params(
    lua: &State,
    args: &[Value],
) -> Result<Option<(i64, i64)>, Error> {
    match args {
        [x, y] => Ok(Some((lua.to_int(Some(x)), lua.to_int(Some(y))))),
        [table @ Value::Table(_)] => get_coord(lua, table),
        _ => Ok(None),
    }
}

/// The square of the arguments; `None` when it is not one of the level.
fn square_of(lua: &State, world: &SimulationWorld, args: &[Value]) -> Result<Option<Coord>, Error> {
    let Some((x, y)) = nhl_get_xy_params(lua, args)? else {
        return Err(nhl_error(lua, "Incorrect arguments"));
    };
    let (x, y) = world.cvt_to_abscoord(x as i32, y as i32);
    Ok(isok(x, y))
}

/// `nh.gettrap(x, y)`.
// C: nhlua.c nhl_gettrap
fn nhl_gettrap(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let Some(at) = square_of(lua, world, &args)? else {
        return Err(nhl_error(lua, "Coordinates out of range"));
    };
    let Some(trap) = world.level.traps.get(&at).copied() else {
        return Err(nhl_error(lua, "No trap at location"));
    };
    Ok(vec![trap_table(lua, &trap)])
}

// C: nhlua.c nhl_gettrap
fn trap_table(lua: &mut State, trap: &TrapRecord) -> Value {
    let table = lua.new_table();
    let t = &table;
    nhl_add_table_entry_int(lua, t, "tx", trap.coord.x as i64);
    nhl_add_table_entry_int(lua, t, "ty", trap.coord.y as i64);
    nhl_add_table_entry_int(lua, t, "ttyp", trap.trap_type as i64);
    nhl_add_table_entry_str(lua, t, "ttyp_name", get_trapname_bytype(trap.trap_type));
    nhl_add_table_entry_bool(lua, t, "tseen", trap.tseen);
    nhl_add_table_entry_bool(lua, t, "madeby_u", trap.madeby_u);
    nhl_add_table_entry_bool(lua, t, "once", trap.once);
    match trap.vl {
        TrapVl::Tnote(note) => nhl_add_table_entry_int(lua, t, "tnote", note.into()),
        TrapVl::Launch2(launch2) => {
            let launch = trap.launch.map_or((0, 0), |c| (c.x as i64, c.y as i64));
            nhl_add_table_entry_int(lua, t, "launchx", launch.0);
            nhl_add_table_entry_int(lua, t, "launchy", launch.1);
            nhl_add_table_entry_int(lua, t, "launch2x", launch2.x as i64);
            nhl_add_table_entry_int(lua, t, "launch2y", launch2.y as i64);
        }
        TrapVl::Conjoined(sides) => nhl_add_table_entry_int(lua, t, "conjoined", sides.into()),
        TrapVl::None if is_pit(trap.trap_type) => nhl_add_table_entry_int(lua, t, "conjoined", 0),
        TrapVl::None | TrapVl::LaunchOtyp(_) => {}
    }
    table
}

/// `nh.deltrap(x, y)`: no error where there is no trap.
// C: nhlua.c nhl_deltrap
fn nhl_deltrap(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    if let Some(at) = square_of(lua, world, &args)? {
        if world.level.traps.contains_key(&at) {
            world.with_events(|world, events| world.deltrap(at, events));
        }
    }
    Ok(Vec::new())
}

/// `nh.getmap(x, y)`: what a square is.
// C: nhlua.c nhl_getmap
fn nhl_getmap(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let Some(at) = square_of(lua, world, &args)? else {
        return Err(nhl_error(lua, "Coordinates out of range"));
    };
    let tile = world.level.get_tile(at).clone();
    let (sq, lit) = (world.level.sq(at), world.level.lit_at(at));
    let table = lua.new_table();
    let t = &table;
    // not modelled: glyph, waslit and typ_name (levltyp_to_name), which no level file reads
    // (interface, M8)
    nhl_add_table_entry_int(lua, t, "typ", tile.typ().into());
    nhl_add_table_entry_char(lua, t, "mapchr", splev_typ2chr(tile.typ() as i8));
    nhl_add_table_entry_int(lua, t, "seenv", sq.seenv.into());
    nhl_add_table_entry_bool(lua, t, "horizontal", sq.horizontal);
    nhl_add_table_entry_bool(lua, t, "lit", lit);
    nhl_add_table_entry_int(lua, t, "roomno", sq.roomno.into());
    nhl_add_table_entry_bool(lua, t, "edge", sq.edge);
    nhl_add_table_entry_bool(lua, t, "candig", sq.candig);
    let has_trap = world.level.traps.contains_key(&at);
    nhl_add_table_entry_bool(lua, t, "has_trap", has_trap);
    let flags = tile_flags(lua, &tile);
    lua.set(t, Value::str("flags"), flags);
    Ok(vec![table])
}

/// The table `flags` of `nh.getmap`.
// C: nhlua.c nhl_getmap
fn tile_flags(lua: &mut State, tile: &Tile) -> Value {
    let flags = tile.flags();
    let named: &[(&str, u8)] = match tile {
        Tile::Door { .. } => &[
            ("broken", 0x1),
            ("isopen", 0x2),
            ("closed", 0x4),
            ("locked", 0x8),
            ("trapped", 0x10),
        ],
        Tile::Altar { .. } => &[("shrine", 0x8)],
        Tile::Throne { .. } => &[("looted", 0x1)],
        Tile::Tree { .. } => &[("looted", 0x1), ("swarm", 0x2)],
        Tile::Fountain { .. } => &[("looted", 0x1), ("warned", 0x2)],
        Tile::Sink { .. } => &[("pudding", 0x1), ("dishwasher", 0x2), ("ring", 0x4)],
        _ => &[],
    };
    let table = lua.new_table();
    if matches!(tile, Tile::Door { .. }) {
        nhl_add_table_entry_bool(lua, &table, "nodoor", flags == 0);
    }
    for &(name, bit) in named {
        nhl_add_table_entry_bool(lua, &table, name, flags & bit != 0);
    }
    table
}

/// `nh.stairways()`: the level's stairs and ladders, the last made first (C's list).
// C: nhlua.c nhl_stairways
fn nhl_stairways(lua: &mut State, world: &mut SimulationWorld, _: Vec<Value>) -> Ret {
    let table = lua.new_table();
    for (i, stairs) in (1..).zip(&world.level.stairs) {
        let row = lua.new_table();
        nhl_add_table_entry_bool(lua, &row, "up", stairs.up);
        nhl_add_table_entry_bool(lua, &row, "ladder", stairs.isladder);
        nhl_add_table_entry_int(lua, &row, "x", stairs.sx.into());
        nhl_add_table_entry_int(lua, &row, "y", stairs.sy.into());
        nhl_add_table_entry_int(lua, &row, "dnum", stairs.tolev.0.into());
        nhl_add_table_entry_int(lua, &row, "dlevel", stairs.tolev.1.into());
        lua.set(&table, Value::Int(i), row);
    }
    Ok(vec![table])
}

/// `nh.flip_level(n)`: 1 is up and down, 2 left and right, 3 both.
// C: nhlua.c nhl_flip_level
fn nhl_flip_level(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let flp = match args.as_slice() {
        [flp] => lua.to_int(Some(flp)) as i32,
        _ => 0,
    };
    let extras = !world.in_mklev;
    world.flip_level(flp, extras);
    Ok(Vec::new())
}

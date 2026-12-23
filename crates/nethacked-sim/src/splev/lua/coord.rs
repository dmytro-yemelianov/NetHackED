//! C `sp_lev.c`: the coordinates a level file gives, and the squares they mean.

use nethacked_lua::{Error, Lua, Value};

use super::args::{field, get_table_int, get_table_int_opt, nhl_add_table_entry_int, nhl_error};
use crate::world::SimulationWorld;

type State = Lua<SimulationWorld>;

/// C `SP_COORD_IS_RANDOM` (sp_lev.h).
pub const SP_COORD_IS_RANDOM: i64 = 0x0100_0000;

/// C `SP_COORD_PACK(x, y)` (sp_lev.h).
// C: sp_lev.h SP_COORD_PACK
pub fn sp_coord_pack(x: i64, y: i64) -> i64 {
    (x & 0xff) + ((y & 0xff) << 16)
}

/// C `SP_COORD_PACK_RANDOM(flags)` (sp_lev.h): a place by chance, of the humidity `flags`
/// (0: the reader's own).
// C: sp_lev.h SP_COORD_PACK_RANDOM
pub fn sp_coord_pack_random(flags: u32) -> i64 {
    SP_COORD_IS_RANDOM | i64::from(flags)
}

/// C `unpacked_coord` (sp_lev.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnpackedCoord {
    pub is_random: bool,
    pub getloc_flags: u32,
    pub x: i32,
    pub y: i32,
}

// C: sp_lev.c get_unpacked_coord
pub fn get_unpacked_coord(loc: i64, defhumidity: u32) -> UnpackedCoord {
    if loc & SP_COORD_IS_RANDOM != 0 {
        let flags = (loc & !SP_COORD_IS_RANDOM) as u32;
        return UnpackedCoord {
            is_random: true,
            getloc_flags: if flags == 0 { defhumidity } else { flags },
            x: -1,
            y: -1,
        };
    }
    UnpackedCoord {
        is_random: false,
        getloc_flags: defhumidity,
        x: (loc & 0xff) as i32,
        y: ((loc >> 16) & 0xff) as i32,
    }
}

/// The entry `entrynum` (from 1) of an array, a number.
// C: sp_lev.c get_table_intarray_entry
pub fn get_table_intarray_entry(lua: &State, table: &Value, entrynum: i64) -> Result<i64, Error> {
    let v = lua.get(table, &Value::Int(entrynum));
    // C's lua_isnumber: a string that reads as a number too
    let number = match &v {
        Value::Str(_) => lua.check_int(Some(&v), State::FIELD).is_ok(),
        v => matches!(v, Value::Int(_) | Value::Float(_)),
    };
    if !number {
        // C prints the number 1 for each entry
        let msg = format!("Array entry #1 is {}, expected number", v.type_name());
        return Err(nhl_error(lua, &msg));
    }
    Ok(lua.to_int(Some(&v)))
}

/// `{ x = X, y = Y }` or `{ X, Y }`; `None` for nil.
// C: sp_lev.c get_coord
pub fn get_coord(lua: &State, v: &Value) -> Result<Option<(i64, i64)>, Error> {
    match v {
        Value::Nil => return Ok(None),
        Value::Table(_) => {}
        _ => return Err(nhl_error(lua, "non-table coord specified")),
    }
    let x = lua.get(v, &Value::str("x"));
    if !x.is_nil() {
        let x = lua.check_int(Some(&x), State::FIELD)?;
        let y = lua.get(v, &Value::str("y"));
        if y.is_nil() {
            return Err(nhl_error(lua, "Not a coordinate"));
        }
        return Ok(Some((x, lua.check_int(Some(&y), State::FIELD)?)));
    }
    if lua.len(v) != 2 {
        return Err(nhl_error(lua, "Not a coordinate"));
    }
    let x = get_table_intarray_entry(lua, v, 1)?;
    Ok(Some((x, get_table_intarray_entry(lua, v, 2)?)))
}

/// The fields `x` and `y`, else the field `coord`; -1, -1 when the table has neither.
// C: sp_lev.c get_table_xy_or_coord
pub fn get_table_xy_or_coord(lua: &State, args: &[Value]) -> Result<(i64, i64), Error> {
    let x = get_table_int_opt(lua, args, "x", -1)?;
    let y = get_table_int_opt(lua, args, "y", -1)?;
    let mut at = (x.into(), y.into());
    if at == (-1, -1) {
        if let Some(coord) = get_coord(lua, &field(lua, args, "coord"))? {
            at = coord;
        }
    }
    Ok(at)
}

/// The region `{ x1, y1, x2, y2 }` in the field `name`; `None` when `optional` and nil.
// C: sp_lev.c get_table_region
pub fn get_table_region(
    lua: &State,
    args: &[Value],
    name: &str,
    optional: bool,
) -> Result<Option<[i64; 4]>, Error> {
    let v = field(lua, args, name);
    if optional && v.is_nil() {
        return Ok(None);
    }
    let v = lua.check_table(Some(&v), State::FIELD)?;
    if lua.len(&v) != 4 {
        return Err(nhl_error(lua, "Not a region"));
    }
    let mut region = [0; 4];
    for (entry, i) in region.iter_mut().zip(1..) {
        *entry = get_table_intarray_entry(lua, &v, i)?;
    }
    Ok(Some(region))
}

/// The fields `x1`, `y1`, `x2`, `y2`, else the field `region`.
// C: sp_lev.c get_table_coords_or_region
pub fn get_table_coords_or_region(lua: &State, args: &[Value]) -> Result<[i32; 4], Error> {
    let mut region = [-1; 4];
    for (value, name) in region.iter_mut().zip(["x1", "y1", "x2", "y2"]) {
        *value = get_table_int_opt(lua, args, name, -1)?;
    }
    if region == [-1; 4] {
        if let Some(given) = get_table_region(lua, args, "region", false)? {
            region = given.map(|v| v as i32);
        }
    }
    Ok(region)
}

impl SimulationWorld {
    /// C's `gc.coder ? gc.coder->croom : NULL`: the room a file is filling.
    pub fn coder_croom(&self) -> Option<usize> {
        self.making.as_ref()?.coder.as_ref()?.croom
    }

    /// The origin of relative coordinates: the coder's room, else the map.
    fn relative_origin(&self) -> (i32, i32) {
        let room = self.coder_croom().and_then(|croom| self.svr_room(croom));
        match (room, &self.making) {
            // C's lx and ly: the engine's rooms have their walls in them
            (Some(room), _) => (room.x1 as i32 + 1, room.y1 as i32 + 1),
            (None, Some(making)) => (making.xstart, making.ystart),
            (None, None) => (0, 0),
        }
    }

    /// Coordinates relative to the coder's room or the map as those of the level.
    // C: sp_lev.c cvt_to_abscoord
    pub fn cvt_to_abscoord(&self, x: i32, y: i32) -> (i32, i32) {
        let (ox, oy) = self.relative_origin();
        (x + ox, y + oy)
    }

    // C: sp_lev.c cvt_to_relcoord
    pub fn cvt_to_relcoord(&self, x: i32, y: i32) -> (i32, i32) {
        let (ox, oy) = self.relative_origin();
        (x - ox, y - oy)
    }
}

/// C `nhl_abs_coord(L)`: `nh.abscoord(x, y)` gives two numbers, `nh.abscoord({x = , y = })` a
/// table.
// C: sp_lev.c nhl_abs_coord
pub fn nhl_abs_coord(
    lua: &mut State,
    world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    match args.as_slice() {
        [x, y] => {
            let (x, y) = (lua.to_int(Some(x)) as i32, lua.to_int(Some(y)) as i32);
            let (x, y) = world.cvt_to_abscoord(x, y);
            Ok(vec![Value::Int(x.into()), Value::Int(y.into())])
        }
        [Value::Table(_)] => {
            let x = get_table_int(lua, &args, "x")?;
            let (x, y) = world.cvt_to_abscoord(x, get_table_int(lua, &args, "y")?);
            let table = lua.new_table();
            nhl_add_table_entry_int(lua, &table, "x", x.into());
            nhl_add_table_entry_int(lua, &table, "y", y.into());
            Ok(vec![table])
        }
        _ => Err(nhl_error(lua, "nhl_abs_coord: Wrong args")),
    }
}

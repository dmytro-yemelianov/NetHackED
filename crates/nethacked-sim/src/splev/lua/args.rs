//! C `nhlua.c`: how a `des`, `nh` or `obj` function reads the table it was given.
//!
//! Each function takes the arguments of the call after [`lcheck_param_table`]: the table is the
//! first of them. For a table inside that table pass `&[inner]`.

use nethacked_lua::{Error, Lua, Value};

use super::mapchr::{check_mapchr, INVALID_TYPE};
use crate::world::SimulationWorld;

type State = Lua<SimulationWorld>;

/// C's stack index -1, in the text of an error about a field.
const FIELD: i32 = State::FIELD;

/// C `nhl_error(L, msg)`: `msg (line N file)`, of the line that called the running function.
// C: nhlua.c nhl_error
pub fn nhl_error(lua: &State, msg: &str) -> Error {
    let (file, line) = lua.caller().unwrap_or(("?", 0));
    Error::msg(format!("{msg} (line {line} {file})"))
}

/// C `lua_getfield(L, -1, name)`: the field of the table that is the first argument.
pub fn field(lua: &State, args: &[Value], name: &str) -> Value {
    args.first()
        .map_or(Value::Nil, |t| lua.get(t, &Value::str(name)))
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).into_owned()
}

/// C `lcheck_param_table(L)`: one table, empty when there is no argument; more arguments are
/// dropped.
// C: nhlua.c lcheck_param_table
pub fn lcheck_param_table(lua: &mut State, args: &mut Vec<Value>) -> Result<(), Error> {
    if args.is_empty() {
        args.push(lua.new_table());
    }
    args.truncate(1);
    lua.check_table(args.first(), 1).map(drop)
}

/// The integer field `name`, which must be there.
// C: nhlua.c get_table_int
pub fn get_table_int(lua: &State, args: &[Value], name: &str) -> Result<i32, Error> {
    Ok(lua.check_int(Some(&field(lua, args, name)), FIELD)? as i32)
}

// C: nhlua.c get_table_int_opt
pub fn get_table_int_opt(
    lua: &State,
    args: &[Value],
    name: &str,
    defval: i32,
) -> Result<i32, Error> {
    match field(lua, args, name) {
        Value::Nil => Ok(defval),
        v => Ok(lua.check_int(Some(&v), FIELD)? as i32),
    }
}

/// The string field `name`, which must be there.
// C: nhlua.c get_table_str
pub fn get_table_str(lua: &State, args: &[Value], name: &str) -> Result<String, Error> {
    lua.check_str(Some(&field(lua, args, name)), FIELD)
        .map(text)
}

/// The string field `name`; `defval` when it is nil. A function is called for its string.
// C: nhlua.c get_table_str_opt
pub fn get_table_str_opt(
    lua: &mut State,
    world: &mut SimulationWorld,
    args: &[Value],
    name: &str,
    defval: Option<&str>,
) -> Result<Option<String>, Error> {
    let v = match field(lua, args, name) {
        f @ Value::Function(_) => {
            let out = lua.call(world, &f, Vec::new())?;
            out.into_iter().next().unwrap_or_default()
        }
        v @ (Value::Str(_) | Value::Nil) => v,
        _ => return Err(nhl_error(lua, "get_table_str_opt: no string")),
    };
    match v {
        Value::Nil => Ok(defval.map(str::to_owned)),
        v => lua.check_str(Some(&v), FIELD).map(|s| Some(text(s))),
    }
}

/// [`get_table_str_opt`] without the world, for a reader of names (`class`, `id`): a function,
/// which no level file gives there, is an error.
// C: nhlua.c get_table_str_opt
pub fn get_table_name_opt(
    lua: &State,
    args: &[Value],
    name: &str,
    defval: Option<&str>,
) -> Result<Option<String>, Error> {
    match field(lua, args, name) {
        Value::Nil => Ok(defval.map(str::to_owned)),
        v @ Value::Str(_) => lua.check_str(Some(&v), FIELD).map(|s| Some(text(s))),
        _ => Err(nhl_error(lua, "get_table_str_opt: no string")),
    }
}

/// C's `int`, not a truth: `true` is 1 and `false` 0, but a string gives its place in
/// "true", "false", "yes", "no" (C's `boolstr2i` is not used), so `"false"` is 1 and `"no"` 3.
// C: nhlua.c get_table_boolean
pub fn get_table_boolean(lua: &State, args: &[Value], name: &str) -> Result<i32, Error> {
    let v = field(lua, args, name);
    match v {
        Value::Str(_) => {
            let options = ["true", "false", "yes", "no"];
            Ok(lua.check_option(Some(&v), FIELD, None, &options)? as i32)
        }
        Value::Bool(b) => Ok(i32::from(b)),
        Value::Int(_) | Value::Float(_) => match lua.check_int(Some(&v), FIELD)? as i32 {
            n @ 0..=1 => Ok(n),
            _ => Err(nhl_error(lua, "Expected a boolean")),
        },
        _ => Err(nhl_error(lua, "Expected a boolean")),
    }
}

// C: nhlua.c get_table_boolean_opt
pub fn get_table_boolean_opt(
    lua: &State,
    args: &[Value],
    name: &str,
    defval: i32,
) -> Result<i32, Error> {
    match field(lua, args, name) {
        Value::Nil => Ok(defval),
        _ => get_table_boolean(lua, args, name),
    }
}

/// The place of the field `name` in `opts`; `defval` is for nil.
// C: nhlua.c get_table_option
pub fn get_table_option(
    lua: &State,
    args: &[Value],
    name: &str,
    defval: Option<&str>,
    opts: &[&str],
) -> Result<usize, Error> {
    lua.check_option(Some(&field(lua, args, name)), FIELD, defval, opts)
}

/// The square type (C's `typ`) of the map character in the field `name`.
// C: nhlua.c get_table_mapchr
pub fn get_table_mapchr(lua: &State, args: &[Value], name: &str) -> Result<i8, Error> {
    let ter = get_table_str(lua, args, name)?;
    mapchr_or_error(lua, &ter)
}

// C: nhlua.c get_table_mapchr_opt
pub fn get_table_mapchr_opt(
    lua: &mut State,
    world: &mut SimulationWorld,
    args: &[Value],
    name: &str,
    defval: i8,
) -> Result<i8, Error> {
    match get_table_str_opt(lua, world, args, name, Some(""))? {
        Some(ter) if !ter.is_empty() => mapchr_or_error(lua, &ter),
        _ => Ok(defval),
    }
}

fn mapchr_or_error(lua: &State, ter: &str) -> Result<i8, Error> {
    match check_mapchr(ter) {
        INVALID_TYPE => Err(nhl_error(lua, "Erroneous map char")),
        typ => Ok(typ),
    }
}

// C: nhlua.c nhl_add_table_entry_int
pub fn nhl_add_table_entry_int(lua: &mut State, table: &Value, name: &str, value: i64) {
    lua.set(table, Value::str(name), Value::Int(value));
}

// C: nhlua.c nhl_add_table_entry_char
pub fn nhl_add_table_entry_char(lua: &mut State, table: &Value, name: &str, value: char) {
    // C's string of one NUL is empty
    let text = Some(value).filter(|&c| c != '\0').map(String::from);
    lua.set(
        table,
        Value::str(name),
        Value::str(text.unwrap_or_default()),
    );
}

/// `None` is C's null pointer, which `lua_pushstring` makes nil.
// C: nhlua.c nhl_add_table_entry_str
pub fn nhl_add_table_entry_str(lua: &mut State, table: &Value, name: &str, value: Option<&str>) {
    lua.set(
        table,
        Value::str(name),
        value.map_or(Value::Nil, Value::str),
    );
}

// C: nhlua.c nhl_add_table_entry_bool
pub fn nhl_add_table_entry_bool(lua: &mut State, table: &Value, name: &str, value: bool) {
    lua.set(table, Value::str(name), Value::Bool(value));
}

/// `region` is `x1`, `y1`, `x2`, `y2`.
// C: nhlua.c nhl_add_table_entry_region
pub fn nhl_add_table_entry_region(lua: &mut State, table: &Value, name: &str, region: [i32; 4]) {
    let inner = lua.new_table();
    for (key, value) in ["x1", "y1", "x2", "y2"].into_iter().zip(region) {
        nhl_add_table_entry_int(lua, &inner, key, value.into());
    }
    lua.set(table, Value::str(name), inner);
}

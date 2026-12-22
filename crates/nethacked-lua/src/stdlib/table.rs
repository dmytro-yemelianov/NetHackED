//! `table`: `insert` and `unpack` (the files use them), `remove`, `concat`.

use crate::error::Error;
use crate::interp::{raw_tostring, MAX_STRING};
use crate::state::{HostFn, Lua};
use crate::value::Value;

use super::{bad_arg, int, opt_int, table_arg};

type Ret = Result<Vec<Value>, Error>;

/// The most values one `unpack` returns.
const MAX_UNPACK: u64 = 1_000_000;

pub(super) fn functions<H>() -> [(&'static str, HostFn<H>); 4] {
    [
        ("insert", insert),
        ("remove", remove),
        ("concat", concat),
        ("unpack", unpack),
    ]
}

fn insert<H>(lua: &mut Lua<H>, host: &mut H, mut args: Vec<Value>) -> Ret {
    let t = table_arg(lua, &args, 1, "insert")?;
    let end = lua.len(&t).wrapping_add(1);
    let pos = match args.len() {
        2 => end,
        3 => int(lua, &args, 2, "insert")?,
        _ => return Err(lua.error_here("wrong number of arguments to 'insert'")),
    };
    let value = args.pop().unwrap_or_default();
    if (pos as u64).wrapping_sub(1) >= end as u64 {
        return Err(bad_arg(lua, 2, "insert", "position out of bounds"));
    }
    let mut i = end;
    while i > pos {
        lua.charge(1)?;
        let v = lua.index(host, &t, &Value::Int(i - 1))?;
        lua.index_set(host, &t, Value::Int(i), v)?;
        i -= 1;
    }
    lua.index_set(host, &t, Value::Int(pos), value)?;
    Ok(Vec::new())
}

fn remove<H>(lua: &mut Lua<H>, host: &mut H, args: Vec<Value>) -> Ret {
    let t = table_arg(lua, &args, 1, "remove")?;
    let n = lua.len(&t);
    let mut pos = opt_int(lua, &args, 2, "remove", n)?;
    if pos != n && (pos as u64).wrapping_sub(1) > n as u64 {
        return Err(bad_arg(lua, 2, "remove", "position out of bounds"));
    }
    let out = lua.index(host, &t, &Value::Int(pos))?;
    while pos < n {
        lua.charge(1)?;
        let v = lua.index(host, &t, &Value::Int(pos + 1))?;
        lua.index_set(host, &t, Value::Int(pos), v)?;
        pos += 1;
    }
    if !out.is_nil() {
        lua.index_set(host, &t, Value::Int(pos), Value::Nil)?;
    }
    Ok(vec![out])
}

fn concat<H>(lua: &mut Lua<H>, host: &mut H, args: Vec<Value>) -> Ret {
    let t = table_arg(lua, &args, 1, "concat")?;
    let sep = match args.get(1) {
        None | Some(Value::Nil) => Vec::new(),
        _ => super::string(lua, &args, 2, "concat")?,
    };
    let from = opt_int(lua, &args, 3, "concat", 1)?;
    let to = opt_int(lua, &args, 4, "concat", lua.len(&t))?;
    let mut out = Vec::new();
    let mut i = from;
    while i <= to {
        let v = lua.index(host, &t, &Value::Int(i))?;
        let Some(s) = raw_tostring(&v) else {
            let msg = format!("invalid value (at index {i}) in table for 'concat'");
            return Err(lua.error_here(&msg));
        };
        lua.charge(1 + s.len() as u64 / 64)?;
        out.extend_from_slice(&s);
        if i == to {
            break;
        }
        out.extend_from_slice(&sep);
        if out.len() > MAX_STRING {
            return Err(lua.error_here("resulting string too large"));
        }
        i += 1;
    }
    Ok(vec![Value::str(out)])
}

fn unpack<H>(lua: &mut Lua<H>, host: &mut H, args: Vec<Value>) -> Ret {
    let t = table_arg(lua, &args, 1, "unpack")?;
    let from = opt_int(lua, &args, 2, "unpack", 1)?;
    let to = opt_int(lua, &args, 3, "unpack", lua.len(&t))?;
    if from > to {
        return Ok(Vec::new());
    }
    let n = (to as u64).wrapping_sub(from as u64).saturating_add(1);
    if n > MAX_UNPACK {
        return Err(lua.error_here("too many results to unpack"));
    }
    lua.charge(n / 8)?;
    let mut out = Vec::with_capacity(n as usize);
    for i in 0..n as i64 {
        out.push(lua.index(host, &t, &Value::Int(from + i))?);
    }
    Ok(out)
}

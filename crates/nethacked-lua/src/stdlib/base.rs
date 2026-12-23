//! The global functions.

use crate::error::Error;
use crate::interp::raw_tostring;
use crate::numfmt::parse_number;
use crate::state::{HostFn, Lua};
use crate::value::Value;

use super::{any, bad_arg, expected, int, opt_int, table_arg};

type Ret = Result<Vec<Value>, Error>;

pub(super) fn functions<H>() -> [(&'static str, HostFn<H>); 12] {
    [
        ("type", type_fn),
        ("tostring", tostring),
        ("tonumber", tonumber),
        ("next", next),
        ("pairs", pairs),
        ("ipairs", ipairs),
        ("select", select),
        ("error", error),
        ("assert", assert),
        ("pcall", pcall),
        ("setmetatable", setmetatable),
        ("getmetatable", getmetatable),
    ]
}

fn type_fn<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let v = any(lua, &args, 1, "type")?;
    Ok(vec![Value::str(v.type_name())])
}

impl<H> Lua<H> {
    /// The text `tostring` gives (`__tostring` and `__name` apply).
    pub fn tostring(&mut self, host: &mut H, v: &Value) -> Result<Vec<u8>, Error> {
        let mm = self.metamethod(v, "__tostring");
        if !mm.is_nil() {
            let out = self.call_value(host, &mm, vec![v.clone()])?;
            return match out.first() {
                Some(Value::Str(s)) => Ok(s.to_vec()),
                _ => Err(self.error_here("'__tostring' must return a string")),
            };
        }
        if let Some(s) = raw_tostring(v) {
            return Ok(s);
        }
        let id = match v {
            Value::Nil => return Ok(b"nil".to_vec()),
            Value::Bool(b) => return Ok(b.to_string().into_bytes()),
            Value::Table(t) => t.0,
            Value::Function(f) => f.0,
            Value::Userdata(u) => u.0,
            _ => 0,
        };
        let kind = match self.metamethod(v, "__name") {
            Value::Str(s) => String::from_utf8_lossy(&s).into_owned(),
            _ => v.type_name().to_string(),
        };
        Ok(format!("{kind}: 0x{:08x}", id + 1).into_bytes())
    }
}

fn tostring<H>(lua: &mut Lua<H>, host: &mut H, args: Vec<Value>) -> Ret {
    let v = any(lua, &args, 1, "tostring")?;
    let s = lua.tostring(host, &v)?;
    Ok(vec![Value::str(s)])
}

fn tonumber<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    if args.get(1).is_none_or(Value::is_nil) {
        let v = any(lua, &args, 1, "tonumber")?;
        return Ok(vec![match &v {
            Value::Int(_) | Value::Float(_) => v,
            Value::Str(s) => parse_number(s).unwrap_or_default(),
            _ => Value::Nil,
        }]);
    }
    let base = int(lua, &args, 2, "tonumber")?;
    let Some(Value::Str(s)) = args.first() else {
        return Err(expected(lua, &args, 1, "tonumber", "string"));
    };
    if !(2..=36).contains(&base) {
        return Err(bad_arg(lua, 2, "tonumber", "base out of range"));
    }
    Ok(vec![in_base(s, base as u32)])
}

fn in_base(s: &[u8], base: u32) -> Value {
    let text = String::from_utf8_lossy(s);
    let text = text.trim_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let (neg, digits) = match text.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, text),
    };
    let mut v: i64 = 0;
    for c in digits.chars() {
        match c.to_digit(base) {
            Some(d) => v = v.wrapping_mul(i64::from(base)).wrapping_add(i64::from(d)),
            None => return Value::Nil,
        }
    }
    if digits.is_empty() {
        return Value::Nil;
    }
    Value::Int(if neg { v.wrapping_neg() } else { v })
}

fn next<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let t = table_arg(lua, &args, 1, "next")?;
    let key = args.get(1).cloned().unwrap_or_default();
    let Value::Table(id) = t else {
        return Ok(vec![Value::Nil]);
    };
    match lua.table(id).and_then(|t| t.next(&key)) {
        Some(Some((k, v))) => Ok(vec![k, v]),
        Some(None) => Ok(vec![Value::Nil]),
        None => Err(lua.error_here("invalid key to 'next'")),
    }
}

fn pairs<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let t = table_arg(lua, &args, 1, "for iterator")?;
    let next = lua.function(next);
    Ok(vec![next, t, Value::Nil])
}

fn ipairs_step<H>(lua: &mut Lua<H>, host: &mut H, args: Vec<Value>) -> Ret {
    let t = args.first().cloned().unwrap_or_default();
    let i = int(lua, &args, 2, "for iterator")?.wrapping_add(1);
    let v = lua.index(host, &t, &Value::Int(i))?;
    Ok(if v.is_nil() {
        vec![Value::Nil]
    } else {
        vec![Value::Int(i), v]
    })
}

fn ipairs<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let t = any(lua, &args, 1, "ipairs")?;
    let step = lua.function(ipairs_step);
    Ok(vec![step, t, Value::Int(0)])
}

fn select<H>(lua: &mut Lua<H>, _: &mut H, mut args: Vec<Value>) -> Ret {
    let count = args.len() as i64 - 1;
    if args.first().and_then(Value::as_bytes) == Some(b"#") {
        return Ok(vec![Value::Int(count)]);
    }
    let mut n = int(lua, &args, 1, "select")?;
    if n < 0 {
        n += count + 1;
    }
    if n < 1 {
        return Err(bad_arg(lua, 1, "select", "index out of range"));
    }
    let from = (n as usize).min(args.len());
    Ok(args.split_off(from))
}

/// Raises `value`; a string gets the position of the `level`th Lua function.
/// Level 1 is the one that called `error` or `assert`, unless a host function
/// (as `pcall`) called that directly.
fn raise<H>(lua: &Lua<H>, mut value: Value, level: i64) -> Error {
    let direct = lua
        .frames
        .iter()
        .rev()
        .nth(1)
        .is_some_and(|f| f.chunk.is_none());
    if let Value::Str(s) = &value {
        let skip = usize::try_from(level - 1)
            .ok()
            .filter(|_| level > 1 || !direct);
        if let Some(position) = skip.and_then(|n| lua.position(n)) {
            let mut text = position.into_bytes();
            text.extend_from_slice(s);
            value = Value::str(text);
        }
    }
    let message = match raw_tostring(&value) {
        Some(s) => String::from_utf8_lossy(&s).into_owned(),
        None => format!("(error object is a {} value)", value.type_name()),
    };
    Error { value, message }
}

fn error<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let value = args.first().cloned().unwrap_or_default();
    let level = opt_int(lua, &args, 2, "error", 1)?;
    Err(raise(lua, value, level))
}

fn assert<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    if any(lua, &args, 1, "assert")?.truthy() {
        return Ok(args);
    }
    let value = args.get(1).cloned();
    let value = value.unwrap_or_else(|| Value::str("assertion failed!"));
    Err(raise(lua, value, 1))
}

fn pcall<H>(lua: &mut Lua<H>, host: &mut H, mut args: Vec<Value>) -> Ret {
    let f = any(lua, &args, 1, "pcall")?;
    args.remove(0);
    Ok(match lua.call_value(host, &f, args) {
        Ok(mut out) => {
            out.insert(0, Value::Bool(true));
            out
        }
        Err(e) => vec![Value::Bool(false), e.value],
    })
}

fn setmetatable<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let t = table_arg(lua, &args, 1, "setmetatable")?;
    let meta = args.get(1).cloned().unwrap_or_default();
    if !(matches!(meta, Value::Table(_)) || args.len() > 1 && meta.is_nil()) {
        return Err(expected(lua, &args, 2, "setmetatable", "nil or table"));
    }
    if !lua.metamethod(&t, "__metatable").is_nil() {
        return Err(lua.error_here("cannot change a protected metatable"));
    }
    lua.set_metatable(&t, &meta);
    Ok(vec![t])
}

fn getmetatable<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let v = any(lua, &args, 1, "getmetatable")?;
    let protected = lua.metamethod(&v, "__metatable");
    Ok(vec![match lua.metatable_of(&v) {
        _ if !protected.is_nil() => protected,
        Some(m) => Value::Table(m),
        None => Value::Nil,
    }])
}

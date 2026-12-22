//! `string`: what the files use (`format`, `match`) and the simple functions
//! beside them.

use crate::error::Error;
use crate::interp::MAX_STRING;
use crate::state::{HostFn, Lua};
use crate::value::Value;

use super::{int, opt_int, string};

type Ret = Result<Vec<Value>, Error>;

pub(super) fn functions<H>() -> [(&'static str, HostFn<H>); 10] {
    [
        ("format", super::format::format),
        ("len", len),
        ("sub", sub),
        ("upper", upper),
        ("lower", lower),
        ("rep", rep),
        ("byte", byte),
        ("char", char_fn),
        ("find", super::pattern::find),
        ("match", super::pattern::match_fn),
    ]
}

/// The byte range `[i, j]` of `s.sub`, with negative positions from the end.
fn range(len: usize, i: i64, j: i64) -> std::ops::Range<usize> {
    let len = len as i64;
    let from = match i {
        i if i > 0 => i,
        i if i == 0 || i < -len => 1,
        i => len + i + 1,
    };
    let to = match j {
        j if j > len => len,
        j if j >= 0 => j,
        j if j < -len => 0,
        j => len + j + 1,
    };
    if from > to {
        return 0..0;
    }
    (from - 1) as usize..to as usize
}

fn len<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let s = string(lua, &args, 1, "len")?;
    Ok(vec![Value::Int(s.len() as i64)])
}

fn sub<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let s = string(lua, &args, 1, "sub")?;
    let i = int(lua, &args, 2, "sub")?;
    let j = opt_int(lua, &args, 3, "sub", -1)?;
    lua.charge(s.len() as u64 / 64)?;
    Ok(vec![Value::str(&s[range(s.len(), i, j)])])
}

fn upper<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let s = string(lua, &args, 1, "upper")?;
    lua.charge(s.len() as u64 / 64)?;
    Ok(vec![Value::str(s.to_ascii_uppercase())])
}

fn lower<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let s = string(lua, &args, 1, "lower")?;
    lua.charge(s.len() as u64 / 64)?;
    Ok(vec![Value::str(s.to_ascii_lowercase())])
}

fn rep<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let s = string(lua, &args, 1, "rep")?;
    let n = int(lua, &args, 2, "rep")?;
    let sep = match args.get(2) {
        None | Some(Value::Nil) => Vec::new(),
        _ => string(lua, &args, 3, "rep")?,
    };
    if n <= 0 || s.len() + sep.len() == 0 {
        return Ok(vec![Value::str("")]);
    }
    let total = (s.len() + sep.len()).checked_mul(n as usize);
    if total.is_none_or(|t| t > MAX_STRING) {
        return Err(lua.error_here("resulting string too large"));
    }
    lua.charge(total.unwrap_or(0) as u64 / 64)?;
    let mut out = s.clone();
    for _ in 1..n {
        out.extend_from_slice(&sep);
        out.extend_from_slice(&s);
    }
    Ok(vec![Value::str(out)])
}

fn byte<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let s = string(lua, &args, 1, "byte")?;
    let i = opt_int(lua, &args, 2, "byte", 1)?;
    let j = opt_int(lua, &args, 3, "byte", i)?;
    let r = range(s.len(), i, j);
    lua.charge(r.len() as u64 / 8)?;
    Ok(s[r].iter().map(|&b| Value::Int(b.into())).collect())
}

fn char_fn<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let mut out = Vec::with_capacity(args.len());
    for n in 1..=args.len() {
        let c = int(lua, &args, n, "char")?;
        let c =
            u8::try_from(c).map_err(|_| super::bad_arg(lua, n, "char", "value out of range"))?;
        out.push(c);
    }
    Ok(vec![Value::str(out)])
}

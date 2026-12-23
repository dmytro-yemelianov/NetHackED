//! `math`: `floor` and `abs` (the files use them) and their neighbours. No
//! `random`: `nhlib.lua` defines it over the host's `nh.rn2`.

use crate::error::Error;
use crate::interp::less;
use crate::numfmt::float_to_int;
use crate::state::{HostFn, Lua};
use crate::value::Value;

use super::{any, bad_arg, num};

type Ret = Result<Vec<Value>, Error>;

pub(super) fn functions<H>() -> [(&'static str, HostFn<H>); 9] {
    [
        ("abs", abs),
        ("floor", floor),
        ("ceil", ceil),
        ("max", max),
        ("min", min),
        ("fmod", fmod),
        ("sqrt", sqrt),
        ("tointeger", tointeger),
        ("type", type_fn),
    ]
}

pub(super) fn constants<H>(lua: &mut Lua<H>, math: &Value) {
    for (name, v) in [
        ("huge", Value::Float(f64::INFINITY)),
        ("pi", Value::Float(std::f64::consts::PI)),
        ("maxinteger", Value::Int(i64::MAX)),
        ("mininteger", Value::Int(i64::MIN)),
    ] {
        lua.set(math, Value::str(name), v);
    }
}

fn as_float(v: &Value) -> f64 {
    match v {
        Value::Int(i) => *i as f64,
        Value::Float(f) => *f,
        _ => 0.0,
    }
}

/// An integer when the float fits one.
fn rounded(f: f64) -> Value {
    float_to_int(f).map_or(Value::Float(f), Value::Int)
}

fn abs<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    Ok(vec![match num(lua, &args, 1, "abs")? {
        Value::Int(i) => Value::Int(i.wrapping_abs()),
        v => Value::Float(as_float(&v).abs()),
    }])
}

fn floor<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    Ok(vec![match num(lua, &args, 1, "floor")? {
        v @ Value::Int(_) => v,
        v => rounded(as_float(&v).floor()),
    }])
}

fn ceil<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    Ok(vec![match num(lua, &args, 1, "ceil")? {
        v @ Value::Int(_) => v,
        v => rounded(as_float(&v).ceil()),
    }])
}

fn extremum<H>(lua: &mut Lua<H>, args: &[Value], name: &str, max: bool) -> Ret {
    let mut best = num(lua, args, 1, name)?;
    for n in 2..=args.len() {
        let v = num(lua, args, n, name)?;
        let better = if max {
            less(&best, &v)
        } else {
            less(&v, &best)
        };
        if better == Ok(true) {
            best = v;
        }
    }
    Ok(vec![best])
}

fn max<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    extremum(lua, &args, "max", true)
}

fn min<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    extremum(lua, &args, "min", false)
}

fn fmod<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let a = num(lua, &args, 1, "fmod")?;
    let b = num(lua, &args, 2, "fmod")?;
    Ok(vec![match (&a, &b) {
        (Value::Int(_), Value::Int(0)) => return Err(bad_arg(lua, 2, "fmod", "zero")),
        (Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_rem(*b)),
        _ => Value::Float(as_float(&a) % as_float(&b)),
    }])
}

fn sqrt<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let a = num(lua, &args, 1, "sqrt")?;
    Ok(vec![Value::Float(as_float(&a).sqrt())])
}

fn tointeger<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let v = any(lua, &args, 1, "tointeger")?;
    Ok(vec![v.as_int().map_or(Value::Nil, Value::Int)])
}

fn type_fn<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Ret {
    let v = any(lua, &args, 1, "type")?;
    let kind = match v {
        Value::Int(_) => Value::str("integer"),
        Value::Float(_) => Value::str("float"),
        _ => Value::Nil,
    };
    Ok(vec![kind])
}

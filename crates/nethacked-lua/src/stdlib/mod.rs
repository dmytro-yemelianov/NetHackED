//! The library: what the level files use of what C's sandbox opens
//! (`nhlua.c` `nhlL_openlibs`). There is no random source.

mod base;
mod format;
mod math;
mod pattern;
mod string;
mod table;

use crate::error::Error;
use crate::state::{HostFn, Lua};
use crate::value::Value;

/// `bad argument #n to 'name' (msg)` at the caller's line.
fn bad_arg<H>(lua: &Lua<H>, n: usize, name: &str, msg: &str) -> Error {
    lua.error_here(&format!("bad argument #{n} to '{name}' ({msg})"))
}

/// The argument `n` (from 1), which must be there.
fn any<H>(lua: &Lua<H>, args: &[Value], n: usize, name: &str) -> Result<Value, Error> {
    args.get(n - 1)
        .cloned()
        .ok_or_else(|| bad_arg(lua, n, name, "value expected"))
}

fn type_of(args: &[Value], n: usize) -> &'static str {
    args.get(n - 1).map_or("no value", Value::type_name)
}

fn expected<H>(lua: &Lua<H>, args: &[Value], n: usize, name: &str, what: &str) -> Error {
    let msg = format!("{what} expected, got {}", type_of(args, n));
    bad_arg(lua, n, name, &msg)
}

fn int<H>(lua: &Lua<H>, args: &[Value], n: usize, name: &str) -> Result<i64, Error> {
    let v = args.get(n - 1).and_then(|v| match v {
        Value::Str(s) => crate::numfmt::parse_number(s),
        v => Some(v.clone()),
    });
    match v {
        Some(v @ (Value::Int(_) | Value::Float(_))) => v
            .as_int()
            .ok_or_else(|| bad_arg(lua, n, name, "number has no integer representation")),
        _ => Err(expected(lua, args, n, name, "number")),
    }
}

/// An integer argument that may be absent or nil.
fn opt_int<H>(
    lua: &Lua<H>,
    args: &[Value],
    n: usize,
    name: &str,
    default: i64,
) -> Result<i64, Error> {
    match args.get(n - 1) {
        None | Some(Value::Nil) => Ok(default),
        _ => int(lua, args, n, name),
    }
}

fn num<H>(lua: &Lua<H>, args: &[Value], n: usize, name: &str) -> Result<Value, Error> {
    let v = match args.get(n - 1) {
        Some(Value::Str(s)) => crate::numfmt::parse_number(s),
        Some(v @ (Value::Int(_) | Value::Float(_))) => Some(v.clone()),
        _ => None,
    };
    v.ok_or_else(|| expected(lua, args, n, name, "number"))
}

/// A string argument (a number converts).
fn string<H>(lua: &Lua<H>, args: &[Value], n: usize, name: &str) -> Result<Vec<u8>, Error> {
    args.get(n - 1)
        .and_then(crate::interp::raw_tostring)
        .ok_or_else(|| expected(lua, args, n, name, "string"))
}

fn table_arg<H>(lua: &Lua<H>, args: &[Value], n: usize, name: &str) -> Result<Value, Error> {
    match args.get(n - 1) {
        Some(v @ Value::Table(_)) => Ok(v.clone()),
        _ => Err(expected(lua, args, n, name, "table")),
    }
}

impl<H> Lua<H> {
    fn library(&mut self, name: &str, fns: &[(&str, HostFn<H>)]) -> Value {
        let table = self.new_table();
        for &(n, f) in fns {
            self.register(&table, n, f);
        }
        self.set_global(name, table.clone());
        table
    }

    pub(crate) fn open_libs(&mut self) {
        let globals = self.globals();
        self.set_global("_G", globals.clone());
        for &(n, f) in &base::functions::<H>() {
            self.register(&globals, n, f);
        }
        let strings = self.library("string", &string::functions::<H>());
        let meta = Value::Table(self.string_meta);
        self.set(&meta, Value::str("__index"), strings);
        self.library("table", &table::functions::<H>());
        let math = self.library("math", &math::functions::<H>());
        math::constants(self, &math);
    }
}

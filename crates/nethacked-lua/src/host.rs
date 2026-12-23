//! What a host function reads its arguments with: the parts of C's `lauxlib`
//! and `lua_tointeger` that `nhlua.c`, `nhlobj.c`, `nhlsel.c` and `sp_lev.c`
//! use, with C Lua's error texts.
//!
//! `v` is the value, `None` for an argument that was not given. `n` is C's
//! stack index in the error's text: the argument's number from 1, or
//! `Lua::FIELD` for a value C has just pushed (a field of a table).

use crate::error::Error;
use crate::interp::raw_tostring;
use crate::numfmt::parse_number;
use crate::state::Lua;
use crate::value::Value;

impl<H> Lua<H> {
    /// C's index -1: the value on the top of the stack.
    pub const FIELD: i32 = -1;

    /// C `luaL_argerror`: `file:line: bad argument #n to 'name' (msg)`, the
    /// name being the one the running host function was registered with.
    pub fn arg_error(&self, n: i32, msg: &str) -> Error {
        let name = self.frames.last().and_then(|f| f.name.as_deref());
        self.arg_error_of(n.into(), name.unwrap_or("?"), msg)
    }

    /// [`Lua::arg_error`] for the function `name`. In a call written with `:`
    /// the number does not count `self`, and `self` has a text of its own.
    pub(crate) fn arg_error_of(&self, mut n: i64, name: &str, msg: &str) -> Error {
        if self.frames.last().is_some_and(|f| f.method) {
            n -= 1;
            if n == 0 {
                return self.error_here(&format!("calling '{name}' on bad self ({msg})"));
            }
        }
        self.error_here(&format!("bad argument #{n} to '{name}' ({msg})"))
    }

    /// C `luaL_typeerror`.
    pub fn type_error(&self, v: Option<&Value>, n: i32, what: &str) -> Error {
        let got = v.map_or("no value", Value::type_name);
        self.arg_error(n, &format!("{what} expected, got {got}"))
    }

    /// The file and the line that called the running host function; None when
    /// a host function called it.
    pub fn caller(&self) -> Option<(&str, u32)> {
        let caller = self.frames.len().checked_sub(2)?;
        let info = self.frames.get(caller)?;
        Some((info.chunk.as_deref()?, info.line))
    }

    /// C `luaL_checkinteger`: a string that reads as an integer converts.
    pub fn check_int(&self, v: Option<&Value>, n: i32) -> Result<i64, Error> {
        match v.and_then(as_number) {
            Some(number) => number
                .as_int()
                .ok_or_else(|| self.arg_error(n, "number has no integer representation")),
            None => Err(self.type_error(v, n, "number")),
        }
    }

    /// C `luaL_checkstring`: a number converts.
    pub fn check_str(&self, v: Option<&Value>, n: i32) -> Result<Vec<u8>, Error> {
        v.and_then(raw_tostring)
            .ok_or_else(|| self.type_error(v, n, "string"))
    }

    /// C `luaL_checkoption`: the index of the value in `options`; `default` is
    /// for nil and for an argument not given.
    pub fn check_option(
        &self,
        v: Option<&Value>,
        n: i32,
        default: Option<&str>,
        options: &[&str],
    ) -> Result<usize, Error> {
        let text = match (v, default) {
            (None | Some(Value::Nil), Some(default)) => default.as_bytes().to_vec(),
            _ => self.check_str(v, n)?,
        };
        let found = options.iter().position(|o| o.as_bytes() == text);
        found.ok_or_else(|| {
            let text = String::from_utf8_lossy(&text);
            self.arg_error(n, &format!("invalid option '{text}'"))
        })
    }

    /// C `luaL_checktype` for a table.
    pub fn check_table(&self, v: Option<&Value>, n: i32) -> Result<Value, Error> {
        match v {
            Some(t @ Value::Table(_)) => Ok(t.clone()),
            _ => Err(self.type_error(v, n, "table")),
        }
    }

    /// C `lua_tointeger`: 0 for what is no integer.
    pub fn to_int(&self, v: Option<&Value>) -> i64 {
        v.and_then(as_number).and_then(|n| n.as_int()).unwrap_or(0)
    }
}

/// C `lua_tonumber`'s conversion.
fn as_number(v: &Value) -> Option<Value> {
    match v {
        Value::Int(_) | Value::Float(_) => Some(v.clone()),
        Value::Str(s) => parse_number(s),
        _ => None,
    }
}

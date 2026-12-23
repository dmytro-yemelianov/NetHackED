//! `string.format`, with C's flags, width and precision.

use crate::error::Error;
use crate::interp::MAX_STRING;
use crate::numfmt::{format_g, non_finite};
use crate::state::Lua;
use crate::value::Value;

use super::{any, bad_arg, int, num};

#[derive(Default)]
struct Spec {
    left: bool,
    plus: bool,
    space: bool,
    alt: bool,
    zero: bool,
    width: usize,
    precision: Option<usize>,
    conv: u8,
}

/// Parses what follows `%`; returns the spec and the bytes read.
fn spec(f: &[u8]) -> Option<(Spec, usize)> {
    let mut s = Spec::default();
    let mut i = 0;
    while let Some(&c) = f.get(i) {
        match c {
            b'-' => s.left = true,
            b'+' => s.plus = true,
            b' ' => s.space = true,
            b'#' => s.alt = true,
            b'0' => s.zero = true,
            _ => break,
        }
        i += 1;
    }
    let digits = |i: &mut usize| {
        let mut n = 0;
        let start = *i;
        while f.get(*i).is_some_and(u8::is_ascii_digit) && *i - start < 2 {
            n = n * 10 + usize::from(f[*i] - b'0');
            *i += 1;
        }
        n
    };
    s.width = digits(&mut i);
    if f.get(i) == Some(&b'.') {
        i += 1;
        s.precision = Some(digits(&mut i));
    }
    s.conv = *f.get(i)?;
    Some((s, i + 1))
}

/// Puts sign, prefix and padding around the digits of a number.
fn pad_number(s: &Spec, negative: bool, prefix: &str, body: String) -> Vec<u8> {
    let sign = match (negative, s.plus, s.space) {
        (true, _, _) => "-",
        (_, true, _) => "+",
        (_, _, true) => " ",
        _ => "",
    };
    let used = sign.len() + prefix.len() + body.len();
    let fill = s.width.saturating_sub(used);
    // the flag 0 does not apply with `-`, a precision of an integer, or inf
    let integer = matches!(s.conv, b'd' | b'i' | b'u' | b'x' | b'X' | b'o');
    let digits = body.bytes().next().is_some_and(|c| c.is_ascii_digit());
    let zeros = s.zero && !s.left && digits && !(integer && s.precision.is_some());
    let out = if s.left {
        format!("{sign}{prefix}{body}{}", " ".repeat(fill))
    } else if zeros {
        format!("{sign}{prefix}{}{body}", "0".repeat(fill))
    } else {
        format!("{}{sign}{prefix}{body}", " ".repeat(fill))
    };
    out.into_bytes()
}

fn integer(s: &Spec, v: i64) -> Vec<u8> {
    let signed = matches!(s.conv, b'd' | b'i');
    let magnitude = if signed { v.unsigned_abs() } else { v as u64 };
    let mut body = match s.conv {
        b'x' => format!("{magnitude:x}"),
        b'X' => format!("{magnitude:X}"),
        b'o' => format!("{magnitude:o}"),
        _ => magnitude.to_string(),
    };
    if let Some(p) = s.precision {
        if p == 0 && magnitude == 0 {
            body.clear();
        }
        body = format!("{}{body}", "0".repeat(p.saturating_sub(body.len())));
    }
    let prefix = match s.conv {
        b'x' if s.alt && v != 0 => "0x",
        b'X' if s.alt && v != 0 => "0X",
        b'o' if s.alt && !body.starts_with('0') => "0",
        _ => "",
    };
    pad_number(s, signed && v < 0, prefix, body)
}

fn floating(s: &Spec, f: f64) -> Vec<u8> {
    let a = f.abs();
    let p = s.precision.unwrap_or(6);
    let mut body = if !f.is_finite() {
        non_finite(a)
    } else {
        match s.conv {
            b'f' | b'F' => format!("{a:.p$}"),
            b'e' | b'E' => {
                let text = format!("{a:.p$e}");
                let (m, e) = text.split_once('e').unwrap_or((&text, "0"));
                let e: i32 = e.parse().unwrap_or(0);
                format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
            }
            _ => format_g(a, p, s.alt),
        }
    };
    if matches!(s.conv, b'E' | b'G' | b'F') {
        body = body.to_ascii_uppercase();
    }
    pad_number(s, f.is_sign_negative() && !f.is_nan(), "", body)
}

fn text(s: &Spec, mut v: Vec<u8>) -> Vec<u8> {
    if let Some(p) = s.precision {
        v.truncate(p);
    }
    let fill = s.width.saturating_sub(v.len());
    if s.left {
        v.resize(v.len() + fill, b' ');
        return v;
    }
    let mut out = vec![b' '; fill];
    out.append(&mut v);
    out
}

impl<H> Lua<H> {
    /// One directive with argument `n`.
    fn directive(
        &mut self,
        host: &mut H,
        s: &Spec,
        args: &[Value],
        n: usize,
    ) -> Result<Vec<u8>, Error> {
        let name = "format";
        Ok(match s.conv {
            b'd' | b'i' | b'u' | b'x' | b'X' | b'o' => integer(s, int(self, args, n, name)?),
            b'c' => text(s, vec![int(self, args, n, name)? as u8]),
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => {
                let f = match num(self, args, n, name)? {
                    Value::Int(i) => i as f64,
                    Value::Float(f) => f,
                    _ => 0.0,
                };
                floating(s, f)
            }
            b's' => {
                let v = any(self, args, n, name)?;
                text(s, self.tostring(host, &v)?)
            }
            c => {
                let msg = format!("invalid conversion '%{}' to 'format'", c as char);
                return Err(self.error_here(&msg));
            }
        })
    }
}

pub(super) fn format<H>(
    lua: &mut Lua<H>,
    host: &mut H,
    args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    let fmt = super::string(lua, &args, 1, "format")?;
    let mut out = Vec::new();
    let mut n = 1;
    let mut i = 0;
    while i < fmt.len() {
        let c = fmt[i];
        i += 1;
        if c != b'%' {
            out.push(c);
            continue;
        }
        if fmt.get(i) == Some(&b'%') {
            out.push(b'%');
            i += 1;
            continue;
        }
        let Some((s, read)) = spec(&fmt[i..]) else {
            return Err(lua.error_here("invalid conversion '%' to 'format'"));
        };
        i += read;
        n += 1;
        if n > args.len() {
            return Err(bad_arg(lua, n, "format", "no value"));
        }
        let part = lua.directive(host, &s, &args, n)?;
        out.extend_from_slice(&part);
        if out.len() > MAX_STRING {
            return Err(lua.error_here("resulting string too large"));
        }
        lua.charge(part.len() as u64 / 64)?;
    }
    lua.charge(fmt.len() as u64 / 64)?;
    Ok(vec![Value::str(out)])
}

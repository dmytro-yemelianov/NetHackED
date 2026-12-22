//! Numbers to text (`%.14g` of 5.4) and text to numbers.

use crate::value::Value;

const TWO63: f64 = 9_223_372_036_854_775_808.0;

/// The integer equal to `f`, if there is one.
pub fn float_to_int(f: f64) -> Option<i64> {
    (f == f.floor() && (-TWO63..TWO63).contains(&f)).then_some(f as i64)
}

/// C's `%g` with a precision; `alt` keeps trailing zeros (flag `#`).
pub fn format_g(f: f64, precision: usize, alt: bool) -> String {
    if !f.is_finite() {
        return non_finite(f);
    }
    let p = precision.clamp(1, 100);
    let sci = format!("{:.*e}", p - 1, f);
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i64 = exp.parse().unwrap_or(0);
    let strip = |s: &str| -> String {
        if alt || !s.contains('.') {
            s.to_string()
        } else {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        }
    };
    if exp < -4 || exp >= p as i64 {
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{}e{}{:02}", strip(mantissa), sign, exp.abs())
    } else {
        strip(&format!("{:.*}", (p as i64 - 1 - exp) as usize, f))
    }
}

/// C's text of an infinity or a NaN.
pub fn non_finite(f: f64) -> String {
    let body = if f.is_nan() { "nan" } else { "inf" };
    if f.is_sign_negative() && !f.is_nan() {
        format!("-{body}")
    } else {
        body.to_string()
    }
}

/// `tostring` of a float: `%.14g`, with `.0` when it looks like an integer.
pub fn float_to_string(f: f64) -> String {
    let mut s = format_g(f, 14, false);
    if s.bytes().all(|c| c == b'-' || c.is_ascii_digit()) {
        s.push_str(".0");
    }
    s
}

/// The number a string converts to, as `tonumber` does.
pub fn parse_number(s: &[u8]) -> Option<Value> {
    let is_space = |c: &u8| matches!(c, b' ' | 9..=13);
    let start = s.iter().position(|c| !is_space(c))?;
    let end = s.iter().rposition(|c| !is_space(c))?;
    let s = std::str::from_utf8(&s[start..=end]).ok()?;
    let (neg, body) = match s.as_bytes().first()? {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    let v = parse_unsigned(body)?;
    Some(match v {
        Value::Int(i) if neg => Value::Int(i.wrapping_neg()),
        Value::Float(f) if neg => Value::Float(-f),
        v => v,
    })
}

/// A numeral without sign or spaces (also the lexer's).
pub fn parse_unsigned(s: &str) -> Option<Value> {
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        return parse_hex(hex);
    }
    let ok = |c: u8| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-');
    let first = *s.as_bytes().first()?;
    if !s.bytes().all(ok) || !(first.is_ascii_digit() || first == b'.') {
        return None;
    }
    if s.bytes().all(|c| c.is_ascii_digit()) {
        if let Ok(i) = s.parse::<i64>() {
            return Some(Value::Int(i));
        }
    }
    s.parse::<f64>().ok().map(Value::Float)
}

fn parse_hex(s: &str) -> Option<Value> {
    let (mantissa, exp) = match s.find(['p', 'P']) {
        Some(i) => (&s[..i], Some(s[i + 1..].parse::<i32>().ok()?)),
        None => (s, None),
    };
    let (int, frac) = match mantissa.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (mantissa, None),
    };
    let digits = int.len() + frac.map_or(0, str::len);
    let hex = |p: &str| p.bytes().all(|c| c.is_ascii_hexdigit());
    if digits == 0 || !hex(int) || !frac.into_iter().all(hex) {
        return None;
    }
    let digit = |c: u8| (c as char).to_digit(16).unwrap_or(0);
    if frac.is_none() && exp.is_none() {
        // hexadecimal integers wrap around
        let v = int.bytes().fold(0u64, |a, c| {
            a.wrapping_mul(16).wrapping_add(u64::from(digit(c)))
        });
        return Some(Value::Int(v as i64));
    }
    let mut v = int.bytes().fold(0.0, |a, c| a * 16.0 + f64::from(digit(c)));
    let mut scale = 1.0 / 16.0;
    for c in frac.unwrap_or("").bytes() {
        v += f64::from(digit(c)) * scale;
        scale /= 16.0;
    }
    Some(Value::Float(v * 2f64.powi(exp.unwrap_or(0))))
}

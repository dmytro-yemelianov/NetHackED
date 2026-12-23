//! Operators: integer and float arithmetic, comparison, concatenation.

use std::cmp::Ordering;

use crate::ast::{BinOp, Expr, UnOp};
use crate::error::Error;
use crate::numfmt::{float_to_int, float_to_string, parse_number};
use crate::state::Lua;
use crate::value::Value;

use super::expr::describe;

/// The longest string the walker builds.
pub(crate) const MAX_STRING: usize = 1 << 24;

/// The number an arithmetic operand stands for (strings convert).
pub(super) fn number(v: &Value) -> Option<Value> {
    match v {
        Value::Int(_) | Value::Float(_) => Some(v.clone()),
        Value::Str(s) => parse_number(s),
        _ => None,
    }
}

pub(super) fn is_numeric(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::Float(_))
}

pub(super) fn float(v: &Value) -> f64 {
    match v {
        Value::Int(i) => *i as f64,
        Value::Float(f) => *f,
        _ => 0.0,
    }
}

fn metaname(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "__add",
        BinOp::Sub => "__sub",
        BinOp::Mul => "__mul",
        BinOp::Div => "__div",
        BinOp::IDiv => "__idiv",
        BinOp::Mod => "__mod",
        BinOp::Pow => "__pow",
        BinOp::Concat => "__concat",
        BinOp::BAnd => "__band",
        BinOp::BOr => "__bor",
        BinOp::BXor => "__bxor",
        BinOp::Shl => "__shl",
        BinOp::Shr => "__shr",
        BinOp::Eq | BinOp::Ne => "__eq",
        BinOp::Lt | BinOp::Gt => "__lt",
        BinOp::Le | BinOp::Ge => "__le",
    }
}

fn int_arith(op: BinOp, a: i64, b: i64) -> Result<i64, &'static str> {
    Ok(match op {
        BinOp::Add => a.wrapping_add(b),
        BinOp::Sub => a.wrapping_sub(b),
        BinOp::Mul => a.wrapping_mul(b),
        BinOp::IDiv if b == 0 => return Err("attempt to divide by zero"),
        BinOp::Mod if b == 0 => return Err("attempt to perform 'n%0'"),
        BinOp::IDiv => {
            let q = a.wrapping_div(b);
            q - i64::from(a.wrapping_rem(b) != 0 && (a < 0) != (b < 0))
        }
        _ => {
            let r = a.wrapping_rem(b);
            if r != 0 && (r < 0) != (b < 0) {
                r + b
            } else {
                r
            }
        }
    })
}

fn float_arith(op: BinOp, a: f64, b: f64) -> f64 {
    match op {
        BinOp::Add => a + b,
        BinOp::Sub => a - b,
        BinOp::Mul => a * b,
        BinOp::Div => a / b,
        BinOp::Pow => a.powf(b),
        BinOp::IDiv => (a / b).floor(),
        _ => {
            let r = a % b;
            if (r > 0.0 && b < 0.0) || (r < 0.0 && b != r && b > 0.0) {
                r + b
            } else {
                r
            }
        }
    }
}

fn shift(a: i64, by: i64) -> i64 {
    match by {
        0..=63 => ((a as u64) << by) as i64,
        -63..=-1 => ((a as u64) >> -by) as i64,
        _ => 0,
    }
}

fn bit_arith(op: BinOp, a: i64, b: i64) -> i64 {
    match op {
        BinOp::BAnd => a & b,
        BinOp::BOr => a | b,
        BinOp::BXor => a ^ b,
        BinOp::Shl => shift(a, b),
        _ => shift(a, b.saturating_neg()),
    }
}

/// Exact order of an integer and a float; `None` with a NaN.
fn int_float(i: i64, f: f64) -> Option<Ordering> {
    if f.is_nan() {
        return None;
    }
    match float_to_int(f.floor()) {
        Some(floor) => Some(match i.cmp(&floor) {
            Ordering::Equal if f > f.floor() => Ordering::Less,
            o => o,
        }),
        None if f > 0.0 => Some(Ordering::Less),
        None => Some(Ordering::Greater),
    }
}

/// The order of two numbers or two strings; `Err` when they have none.
fn order(a: &Value, b: &Value) -> Result<Option<Ordering>, ()> {
    Ok(match (a, b) {
        (Value::Int(x), Value::Int(y)) => Some(x.cmp(y)),
        (Value::Float(x), Value::Float(y)) => x.partial_cmp(y),
        (Value::Int(x), Value::Float(y)) => int_float(*x, *y),
        (Value::Float(x), Value::Int(y)) => int_float(*y, *x).map(Ordering::reverse),
        (Value::Str(x), Value::Str(y)) => Some(x.cmp(y)),
        _ => return Err(()),
    })
}

/// `a < b` of two numbers or strings (for the library).
pub(crate) fn less(a: &Value, b: &Value) -> Result<bool, ()> {
    order(a, b).map(|o| o == Some(Ordering::Less))
}

fn less_equal(a: &Value, b: &Value) -> Result<bool, ()> {
    order(a, b).map(|o| matches!(o, Some(Ordering::Less | Ordering::Equal)))
}

/// The text of a string or number, as concatenation takes it.
pub(crate) fn raw_tostring(v: &Value) -> Option<Vec<u8>> {
    match v {
        Value::Str(s) => Some(s.to_vec()),
        Value::Int(i) => Some(i.to_string().into_bytes()),
        Value::Float(f) => Some(float_to_string(*f).into_bytes()),
        _ => None,
    }
}

impl<H> Lua<H> {
    /// Calls the metamethod of either operand, the left first.
    fn meta_binary(
        &mut self,
        host: &mut H,
        name: &str,
        a: &Value,
        b: &Value,
    ) -> Result<Option<Value>, Error> {
        let mut mm = self.metamethod(a, name);
        if mm.is_nil() {
            mm = self.metamethod(b, name);
        }
        if mm.is_nil() {
            return Ok(None);
        }
        let out = self.call_value(host, &mm, vec![a.clone(), b.clone()])?;
        Ok(Some(out.into_iter().next().unwrap_or_default()))
    }

    pub(crate) fn binary(
        &mut self,
        host: &mut H,
        op: BinOp,
        (a, b): (Value, Value),
        exprs: (&Expr, &Expr),
    ) -> Result<Value, Error> {
        match op {
            BinOp::Eq => Ok(self.equals(host, &a, &b)?.into()),
            BinOp::Ne => Ok((!self.equals(host, &a, &b)?).into()),
            BinOp::Lt => self.compare(host, "__lt", &a, &b),
            BinOp::Le => self.compare(host, "__le", &a, &b),
            BinOp::Gt => self.compare(host, "__lt", &b, &a),
            BinOp::Ge => self.compare(host, "__le", &b, &a),
            BinOp::Concat => self.concat(host, a, b, exprs),
            BinOp::BAnd | BinOp::BOr | BinOp::BXor | BinOp::Shl | BinOp::Shr => {
                self.bitwise(host, op, (a, b), exprs)
            }
            _ => self.arith(host, op, (a, b), exprs),
        }
    }

    fn equals(&mut self, host: &mut H, a: &Value, b: &Value) -> Result<bool, Error> {
        Ok(match (a, b) {
            (Value::Int(x), Value::Float(y)) | (Value::Float(y), Value::Int(x)) => {
                int_float(*x, *y) == Some(Ordering::Equal)
            }
            (Value::Float(x), Value::Float(y)) => x == y,
            (Value::Table(x), Value::Table(y)) if x != y => self
                .meta_binary(host, "__eq", a, b)?
                .is_some_and(|v| v.truthy()),
            (Value::Userdata(x), Value::Userdata(y)) if x != y => self
                .meta_binary(host, "__eq", a, b)?
                .is_some_and(|v| v.truthy()),
            _ => a == b,
        })
    }

    fn compare(&mut self, host: &mut H, name: &str, a: &Value, b: &Value) -> Result<Value, Error> {
        let plain = if name == "__lt" {
            less(a, b)
        } else {
            less_equal(a, b)
        };
        if let Ok(r) = plain {
            return Ok(r.into());
        }
        if let Some(v) = self.meta_binary(host, name, a, b)? {
            return Ok(v.truthy().into());
        }
        let (x, y) = (a.type_name(), b.type_name());
        let msg = if x == y {
            format!("attempt to compare two {x} values")
        } else {
            format!("attempt to compare {x} with {y}")
        };
        Err(self.error_here(&msg))
    }

    fn concat(
        &mut self,
        host: &mut H,
        a: Value,
        b: Value,
        (ea, eb): (&Expr, &Expr),
    ) -> Result<Value, Error> {
        if let (Some(mut x), Some(y)) = (raw_tostring(&a), raw_tostring(&b)) {
            let n = x.len() + y.len();
            if n > MAX_STRING {
                return Err(self.error_here("resulting string too large"));
            }
            self.charge(n as u64 / 64)?;
            x.extend_from_slice(&y);
            return Ok(Value::str(x));
        }
        if let Some(v) = self.meta_binary(host, "__concat", &a, &b)? {
            return Ok(v);
        }
        let (bad, e) = if raw_tostring(&a).is_none() {
            (a, ea)
        } else {
            (b, eb)
        };
        let msg = format!(
            "attempt to concatenate a {} value{}",
            bad.type_name(),
            describe(e)
        );
        Err(self.error_here(&msg))
    }

    /// The error of an operand that is no number, after the metamethods.
    fn operand_error(
        &self,
        what: &str,
        (a, b): (&Value, &Value),
        (ea, eb): (&Expr, &Expr),
        is_number: fn(&Value) -> bool,
    ) -> Error {
        let (bad, e) = if !is_number(a) {
            (a, ea)
        } else {
            (b, eb)
        };
        let msg = format!(
            "attempt to {what} a {} value{}",
            bad.type_name(),
            describe(e)
        );
        self.error_here(&msg)
    }

    fn arith(
        &mut self,
        host: &mut H,
        op: BinOp,
        (a, b): (Value, Value),
        exprs: (&Expr, &Expr),
    ) -> Result<Value, Error> {
        let (Some(x), Some(y)) = (number(&a), number(&b)) else {
            return match self.meta_binary(host, metaname(op), &a, &b)? {
                Some(v) => Ok(v),
                None => {
                    let is_number = |v: &Value| number(v).is_some();
                    Err(self.operand_error("perform arithmetic on", (&a, &b), exprs, is_number))
                }
            };
        };
        match (&x, &y) {
            (Value::Int(x), Value::Int(y)) if !matches!(op, BinOp::Div | BinOp::Pow) => {
                int_arith(op, *x, *y)
                    .map(Value::Int)
                    .map_err(|m| self.error_here(m))
            }
            _ => Ok(Value::Float(float_arith(op, float(&x), float(&y)))),
        }
    }

    /// Bitwise operators take numbers only: unlike arithmetic they convert no
    /// string (`lvm.c` `luaV_tointegerns`).
    fn bitwise(
        &mut self,
        host: &mut H,
        op: BinOp,
        (a, b): (Value, Value),
        exprs: (&Expr, &Expr),
    ) -> Result<Value, Error> {
        if !(is_numeric(&a) && is_numeric(&b)) {
            return match self.meta_binary(host, metaname(op), &a, &b)? {
                Some(v) => Ok(v),
                None => {
                    let what = "perform bitwise operation on";
                    Err(self.operand_error(what, (&a, &b), exprs, is_numeric))
                }
            };
        }
        match (a.as_int(), b.as_int()) {
            (Some(x), Some(y)) => Ok(Value::Int(bit_arith(op, x, y))),
            _ => Err(self.error_here("number has no integer representation")),
        }
    }

    pub(crate) fn unary(
        &mut self,
        host: &mut H,
        op: UnOp,
        v: Value,
        e: &Expr,
        line: u32,
    ) -> Result<Value, Error> {
        if op == UnOp::Not {
            return Ok((!v.truthy()).into());
        }
        self.set_line(line);
        let (name, what) = match op {
            UnOp::Len => ("__len", "get length of"),
            UnOp::Neg => ("__unm", "perform arithmetic on"),
            _ => ("__bnot", "perform bitwise operation on"),
        };
        match (op, &v, number(&v)) {
            (UnOp::Len, Value::Str(s), _) => return Ok(Value::Int(s.len() as i64)),
            (UnOp::Neg, _, Some(Value::Int(i))) => return Ok(Value::Int(i.wrapping_neg())),
            (UnOp::Neg, _, Some(Value::Float(f))) => return Ok(Value::Float(-f)),
            (UnOp::BNot, v, _) if is_numeric(v) => {
                return match v.as_int() {
                    Some(i) => Ok(Value::Int(!i)),
                    None => Err(self.error_here("number has no integer representation")),
                }
            }
            _ => {}
        }
        if let Some(r) = self.meta_binary(host, name, &v, &v)? {
            return Ok(r);
        }
        if let (UnOp::Len, Value::Table(_)) = (op, &v) {
            return Ok(Value::Int(self.len(&v)));
        }
        let msg = format!("attempt to {what} a {} value{}", v.type_name(), describe(e));
        Err(self.error_here(&msg))
    }
}

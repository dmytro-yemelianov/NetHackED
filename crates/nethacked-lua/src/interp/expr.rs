//! Expressions. A plain local that is an operand, and a local or upvalue that
//! is indexed, is read when the instruction runs, after the other operand or
//! the key, as in the reference's code.

use crate::ast::{BinOp, Call, Expr, Field};
use crate::error::Error;
use crate::state::Lua;
use crate::value::Value;

use super::Frame;

/// Positional items of a constructor are stored in batches of this size.
const FLUSH: usize = 50;

/// ` (global 'x')` and the like, for error messages.
pub(crate) fn describe(e: &Expr) -> String {
    let named = |kind: &str, n: &[u8]| format!(" ({kind} '{}')", String::from_utf8_lossy(n));
    match e {
        Expr::Local(_, n) => named("local", n),
        Expr::Upvalue(_, n) => named("upvalue", n),
        Expr::Global(n) => named("global", n),
        Expr::Index(_, key, _) => match &**key {
            Expr::Str(n) => named("field", n),
            _ => named("field", b"?"),
        },
        _ => String::new(),
    }
}

impl<H> Lua<H> {
    pub(crate) fn eval(&mut self, host: &mut H, fr: &mut Frame, e: &Expr) -> Result<Value, Error> {
        Ok(match e {
            Expr::Nil => Value::Nil,
            Expr::True => Value::Bool(true),
            Expr::False => Value::Bool(false),
            Expr::Int(i) => Value::Int(*i),
            Expr::Float(f) => Value::Float(*f),
            Expr::Str(s) => Value::Str(s.clone()),
            Expr::Vararg => fr.varargs.first().cloned().unwrap_or_default(),
            Expr::Local(slot, _) => self.local(fr, *slot),
            Expr::Upvalue(i, _) => self.cell(fr.ups[*i as usize]),
            Expr::Global(name) => {
                let globals = self.globals();
                self.index(host, &globals, &Value::Str(name.clone()))?
            }
            Expr::Index(obj, key, line) => self.index_expr(host, fr, obj, key, *line)?,
            Expr::Call(call) => {
                let values = self.call_expr(host, fr, call)?;
                values.into_iter().next().unwrap_or_default()
            }
            Expr::Function(proto) => self.closure(fr, proto),
            Expr::Table(fields, line) => self.constructor(host, fr, fields, *line)?,
            Expr::Binary(op, a, b, line) => self.binary_expr(host, fr, *op, (a, b), *line)?,
            Expr::And(a, b) => {
                let a = self.eval(host, fr, a)?;
                if a.truthy() {
                    self.eval(host, fr, b)?
                } else {
                    a
                }
            }
            Expr::Or(a, b) => {
                let a = self.eval(host, fr, a)?;
                if a.truthy() {
                    a
                } else {
                    self.eval(host, fr, b)?
                }
            }
            Expr::Unary(op, a, line) => {
                let v = self.eval(host, fr, a)?;
                self.unary(host, *op, v, a, *line)?
            }
            Expr::Paren(inner) => self.eval(host, fr, inner)?,
        })
    }

    /// The values of a list: every one of the last call or `...`.
    pub(crate) fn expr_list(
        &mut self,
        host: &mut H,
        fr: &mut Frame,
        exprs: &[Expr],
    ) -> Result<Vec<Value>, Error> {
        let mut out = Vec::with_capacity(exprs.len());
        for (i, e) in exprs.iter().enumerate() {
            if i + 1 == exprs.len() {
                self.eval_multi(host, fr, e, &mut out)?;
            } else {
                out.push(self.eval(host, fr, e)?);
            }
        }
        Ok(out)
    }

    fn eval_multi(
        &mut self,
        host: &mut H,
        fr: &mut Frame,
        e: &Expr,
        out: &mut Vec<Value>,
    ) -> Result<(), Error> {
        match e {
            Expr::Call(call) => out.append(&mut self.call_expr(host, fr, call)?),
            Expr::Vararg => {
                self.charge(fr.varargs.len() as u64 / 8)?;
                out.extend(fr.varargs.iter().cloned());
            }
            _ => out.push(self.eval(host, fr, e)?),
        }
        Ok(())
    }

    pub(crate) fn call_expr(
        &mut self,
        host: &mut H,
        fr: &mut Frame,
        call: &Call,
    ) -> Result<Vec<Value>, Error> {
        let mut args = Vec::with_capacity(call.args.len() + 1);
        let mut f = self.eval(host, fr, &call.func)?;
        if let Some(method) = &call.method {
            self.set_line(call.line);
            let key = Value::Str(method.clone());
            let obj = std::mem::take(&mut f);
            if !self.indexable(&obj) {
                return Err(self.index_error(&obj, &call.func));
            }
            f = self.index(host, &obj, &key)?;
            args.push(obj);
        }
        for (i, e) in call.args.iter().enumerate() {
            if i + 1 == call.args.len() {
                self.eval_multi(host, fr, e, &mut args)?;
            } else {
                args.push(self.eval(host, fr, e)?);
            }
        }
        self.set_line(call.line);
        if !matches!(f, Value::Function(_)) && self.metamethod(&f, "__call").is_nil() {
            let name = match &call.method {
                Some(m) => format!(" (method '{}')", String::from_utf8_lossy(m)),
                None => describe(&call.func),
            };
            let msg = format!("attempt to call a {} value{name}", f.type_name());
            return Err(self.error_here(&msg));
        }
        self.call_as(host, &f, args, call.method.is_some())
    }

    fn index_error(&mut self, obj: &Value, expr: &Expr) -> Error {
        let msg = format!(
            "attempt to index a {} value{}",
            obj.type_name(),
            describe(expr)
        );
        self.error_here(&msg)
    }

    fn index_expr(
        &mut self,
        host: &mut H,
        fr: &mut Frame,
        obj: &Expr,
        key: &Expr,
        line: u32,
    ) -> Result<Value, Error> {
        let (o, k) = if matches!(obj, Expr::Local(..) | Expr::Upvalue(..)) {
            let k = self.eval(host, fr, key)?;
            (self.eval(host, fr, obj)?, k)
        } else {
            let o = self.eval(host, fr, obj)?;
            (o, self.eval(host, fr, key)?)
        };
        self.set_line(line);
        if !self.indexable(&o) {
            return Err(self.index_error(&o, obj));
        }
        self.index(host, &o, &k)
    }

    fn binary_expr(
        &mut self,
        host: &mut H,
        fr: &mut Frame,
        op: BinOp,
        (a, b): (&Expr, &Expr),
        line: u32,
    ) -> Result<Value, Error> {
        let (x, y) = match a {
            Expr::Local(slot, _) if op != BinOp::Concat => {
                let y = self.eval(host, fr, b)?;
                (self.local(fr, *slot), y)
            }
            _ => {
                let x = self.eval(host, fr, a)?;
                (x, self.eval(host, fr, b)?)
            }
        };
        self.set_line(line);
        self.binary(host, op, (x, y), (a, b))
    }

    fn constructor(
        &mut self,
        host: &mut H,
        fr: &mut Frame,
        fields: &[Field],
        line: u32,
    ) -> Result<Value, Error> {
        self.charge(1 + fields.len() as u64 / 8)?;
        let table = self.new_table();
        let mut pending = Vec::new();
        let mut stored = 0;
        for (i, field) in fields.iter().enumerate() {
            match field {
                Field::Item(e) if i + 1 == fields.len() => {
                    self.eval_multi(host, fr, e, &mut pending)?;
                }
                Field::Item(e) => pending.push(self.eval(host, fr, e)?),
                Field::Pair(k, v) => {
                    let k = self.eval(host, fr, k)?;
                    let v = self.eval(host, fr, v)?;
                    self.set_line(line);
                    self.check_key(&k)?;
                    self.set(&table, k, v);
                }
            }
            if pending.len() >= FLUSH {
                stored = self.store_items(&table, stored, &mut pending);
            }
        }
        self.store_items(&table, stored, &mut pending);
        Ok(table)
    }

    fn store_items(&mut self, table: &Value, stored: i64, items: &mut Vec<Value>) -> i64 {
        let n = stored + items.len() as i64;
        if let Value::Table(t) = table {
            if let Some(t) = self.tables.get_mut(t.0) {
                for (i, v) in items.drain(..).enumerate() {
                    t.set_item(stored + i as i64 + 1, v);
                }
            }
        }
        n
    }
}

//! Statements.

use crate::ast::{Block, Expr, GenFor, NumFor, Stmt, UpDesc};
use crate::error::Error;
use crate::state::{Function, Lua};
use crate::value::Value;

use super::ops::{float, number};
use super::{Flow, Frame, Slot};

/// The state of a numeric `for`.
enum Count {
    Int { i: i64, step: i64, left: u64 },
    Float { x: f64, stop: f64, step: f64 },
}

impl Count {
    fn next(&mut self) -> Option<Value> {
        match self {
            Count::Int { i, step, left } => {
                if *left == 0 {
                    return None;
                }
                *left -= 1;
                let v = *i;
                *i = i.wrapping_add(*step);
                Some(Value::Int(v))
            }
            Count::Float { x, stop, step } => {
                let inside = if *step > 0.0 {
                    *x <= *stop
                } else {
                    *x >= *stop
                };
                inside.then(|| {
                    let v = *x;
                    *x += *step;
                    Value::Float(v)
                })
            }
        }
    }
}

/// An integer loop: the limit is rounded towards the start and the number of
/// turns counted first, so nothing wraps around.
fn int_count(i: i64, stop: f64, exact: Option<i64>, step: i64) -> Count {
    let rounded = if step > 0 { stop.floor() } else { stop.ceil() };
    let beyond = if step > 0 {
        rounded < i64::MIN as f64
    } else {
        rounded > i64::MAX as f64
    };
    let limit = exact.unwrap_or(rounded as i64);
    let empty = stop.is_nan()
        || (exact.is_none() && beyond)
        || if step > 0 { i > limit } else { i < limit };
    let left = if empty {
        0
    } else {
        (limit.abs_diff(i) / step.unsigned_abs()).saturating_add(1)
    };
    Count::Int { i, step, left }
}

impl<H> Lua<H> {
    pub(crate) fn block(
        &mut self,
        host: &mut H,
        fr: &mut Frame,
        block: &Block,
    ) -> Result<Flow, Error> {
        for stmt in block {
            self.charge(1)?;
            match self.statement(host, fr, stmt)? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }

    fn statement(&mut self, host: &mut H, fr: &mut Frame, stmt: &Stmt) -> Result<Flow, Error> {
        match stmt {
            Stmt::Call(call) => {
                self.call_expr(host, fr, call)?;
            }
            Stmt::Local(slots, exprs) => {
                let mut values = self.expr_list(host, fr, exprs)?.into_iter();
                for &slot in slots {
                    self.declare(fr, slot, values.next().unwrap_or_default());
                }
            }
            Stmt::LocalFunction(slot, proto) => {
                self.declare(fr, *slot, Value::Nil);
                let f = self.closure(fr, proto);
                self.set_local(fr, *slot, f);
            }
            Stmt::Assign(targets, exprs, line) => self.assign(host, fr, targets, exprs, *line)?,
            Stmt::Do(body) => return self.block(host, fr, body),
            Stmt::While(cond, body) => return self.while_loop(host, fr, cond, body),
            Stmt::Repeat(body, cond) => return self.repeat_loop(host, fr, body, cond),
            Stmt::If(arms, other) => {
                for (cond, body) in arms {
                    if self.eval(host, fr, cond)?.truthy() {
                        return self.block(host, fr, body);
                    }
                }
                if let Some(body) = other {
                    return self.block(host, fr, body);
                }
            }
            Stmt::NumFor(f) => return self.num_for(host, fr, f),
            Stmt::GenFor(f) => return self.gen_for(host, fr, f),
            Stmt::Return(exprs) => return Ok(Flow::Return(self.expr_list(host, fr, exprs)?)),
            Stmt::Break => return Ok(Flow::Break),
        }
        Ok(Flow::Normal)
    }

    pub(crate) fn closure(
        &mut self,
        fr: &Frame,
        proto: &std::sync::Arc<crate::ast::Proto>,
    ) -> Value {
        let ups = proto
            .upvalues
            .iter()
            .map(|d| match d {
                UpDesc::Local(slot) => match fr.locals[*slot as usize] {
                    Slot::Cell(c) => c,
                    // every captured local is declared in a cell
                    Slot::Value(_) => self.cells.add(Value::Nil),
                },
                UpDesc::Up(i) => fr.ups[*i as usize],
            })
            .collect();
        self.new_function(Function::Lua(proto.clone(), ups))
    }

    fn while_loop(
        &mut self,
        host: &mut H,
        fr: &mut Frame,
        cond: &Expr,
        body: &Block,
    ) -> Result<Flow, Error> {
        while self.eval(host, fr, cond)?.truthy() {
            self.charge(1)?;
            match self.block(host, fr, body)? {
                Flow::Normal => {}
                Flow::Break => break,
                ret => return Ok(ret),
            }
        }
        Ok(Flow::Normal)
    }

    fn repeat_loop(
        &mut self,
        host: &mut H,
        fr: &mut Frame,
        body: &Block,
        cond: &Expr,
    ) -> Result<Flow, Error> {
        loop {
            self.charge(1)?;
            match self.block(host, fr, body)? {
                Flow::Normal => {}
                Flow::Break => break,
                ret => return Ok(ret),
            }
            if self.eval(host, fr, cond)?.truthy() {
                break;
            }
        }
        Ok(Flow::Normal)
    }

    /// Start, limit and step, checked in the order of the reference
    /// (`lvm.c` `forprep`); a numeric string converts.
    fn count(&mut self, host: &mut H, fr: &mut Frame, f: &NumFor) -> Result<Count, Error> {
        let start = self.eval(host, fr, &f.start)?;
        let stop = self.eval(host, fr, &f.stop)?;
        let step = match &f.step {
            Some(e) => self.eval(host, fr, e)?,
            None => Value::Int(1),
        };
        let convert = |lua: &mut Self, v: &Value, what: &str| {
            number(v).ok_or_else(|| {
                let got = v.type_name();
                let msg = format!("bad 'for' {what} (number expected, got {got})");
                lua.error_at(f.line, &msg)
            })
        };
        // An integer loop is decided before any string converts.
        if let (Value::Int(i), Value::Int(s)) = (&start, &step) {
            let (i, s) = (*i, *s);
            if s == 0 {
                return Err(self.error_at(f.line, "'for' step is zero"));
            }
            let limit = convert(self, &stop, "limit")?;
            let exact = match limit {
                Value::Int(n) => Some(n),
                _ => None,
            };
            return Ok(int_count(i, float(&limit), exact, s));
        }
        let limit = float(&convert(self, &stop, "limit")?);
        let by = float(&convert(self, &step, "step")?);
        let x = float(&convert(self, &start, "initial value")?);
        if by == 0.0 {
            return Err(self.error_at(f.line, "'for' step is zero"));
        }
        Ok(Count::Float {
            x,
            stop: limit,
            step: by,
        })
    }

    fn num_for(&mut self, host: &mut H, fr: &mut Frame, f: &NumFor) -> Result<Flow, Error> {
        let mut count = self.count(host, fr, f)?;
        while let Some(v) = count.next() {
            self.charge(1)?;
            self.declare(fr, f.var, v);
            match self.block(host, fr, &f.body)? {
                Flow::Normal => {}
                Flow::Break => break,
                ret => return Ok(ret),
            }
        }
        Ok(Flow::Normal)
    }

    fn gen_for(&mut self, host: &mut H, fr: &mut Frame, f: &GenFor) -> Result<Flow, Error> {
        let mut head = self.expr_list(host, fr, &f.exprs)?;
        head.resize(3, Value::Nil);
        let (func, state, mut control) = (head[0].clone(), head[1].clone(), head[2].clone());
        loop {
            self.charge(1)?;
            self.set_line(f.line);
            let values = self.call_value(host, &func, vec![state.clone(), control])?;
            control = values.first().cloned().unwrap_or_default();
            if control.is_nil() {
                return Ok(Flow::Normal);
            }
            let mut values = values.into_iter();
            for &slot in &f.vars {
                self.declare(fr, slot, values.next().unwrap_or_default());
            }
            match self.block(host, fr, &f.body)? {
                Flow::Normal => {}
                Flow::Break => return Ok(Flow::Normal),
                ret => return Ok(ret),
            }
        }
    }
}

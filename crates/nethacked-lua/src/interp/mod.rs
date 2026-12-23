//! The tree walker: calls, frames, errors and the two limits.

mod assign;
mod expr;
mod index;
mod ops;
mod stmt;

pub(crate) use ops::{less, raw_tostring, MAX_STRING};

use std::sync::Arc;

use crate::ast::Proto;
use crate::error::Error;
use crate::state::{CallInfo, Function, Lua};
use crate::value::Value;

/// The most nesting of calls, weighted by the depth of each body, so that the
/// walker's own recursion stays inside a small thread stack.
const MAX_CALL_WEIGHT: usize = 1200;
/// What a host function that may call back costs against `MAX_CALL_WEIGHT`.
const HOST_COST: usize = 6;
const CALL_COST: usize = 4;

pub(crate) enum Slot {
    Value(Value),
    Cell(u32),
}

pub(crate) struct Frame {
    pub proto: Arc<Proto>,
    pub ups: Arc<[u32]>,
    pub locals: Vec<Slot>,
    pub varargs: Vec<Value>,
}

pub(crate) enum Flow {
    Normal,
    Break,
    Return(Vec<Value>),
}

impl<H> Lua<H> {
    /// An error at the line now running: of the innermost Lua function, or of
    /// the caller of a host function. None when a host function called that.
    pub fn error_here(&self, msg: &str) -> Error {
        let near = self.frames.iter().rev().take(2);
        let position = if near.into_iter().any(|f| f.chunk.is_some()) {
            self.position(0)
        } else {
            None
        };
        match position {
            Some(p) => Error::msg(format!("{p}{msg}")),
            None => Error::msg(msg),
        }
    }

    /// `file:line: ` of the `skip`th Lua function from the innermost.
    pub(crate) fn position(&self, skip: usize) -> Option<String> {
        let mut lua = self.frames.iter().rev().filter(|f| f.chunk.is_some());
        let info = lua.nth(skip)?;
        Some(format!("{}:{}: ", info.chunk.as_ref()?, info.line))
    }

    /// An error at `line` of the running function.
    pub(crate) fn error_at(&mut self, line: u32, msg: &str) -> Error {
        self.set_line(line);
        self.error_here(msg)
    }

    pub(crate) fn set_line(&mut self, line: u32) {
        if let Some(f) = self.frames.last_mut() {
            f.line = line;
        }
    }

    /// Takes `n` steps off the limit.
    pub(crate) fn charge(&mut self, n: u64) -> Result<(), Error> {
        match self.steps_left.checked_sub(n) {
            Some(left) => {
                self.steps_left = left;
                Ok(())
            }
            None => {
                self.steps_left = 0;
                Err(self.error_here("step limit exceeded"))
            }
        }
    }

    pub(crate) fn call_value(
        &mut self,
        host: &mut H,
        f: &Value,
        args: Vec<Value>,
    ) -> Result<Vec<Value>, Error> {
        self.call_as(host, f, args, false)
    }

    /// [`Lua::call_value`]; `method` marks a call written with `:`.
    pub(crate) fn call_as(
        &mut self,
        host: &mut H,
        f: &Value,
        mut args: Vec<Value>,
        method: bool,
    ) -> Result<Vec<Value>, Error> {
        let mut f = f.clone();
        if !matches!(f, Value::Function(_)) {
            let mm = self.metamethod(&f, "__call");
            if !matches!(mm, Value::Function(_)) {
                let msg = format!("attempt to call a {} value", f.type_name());
                return Err(self.error_here(&msg));
            }
            args.insert(0, std::mem::replace(&mut f, mm));
        }
        let Value::Function(id) = f else {
            return Ok(Vec::new());
        };
        self.charge(1)?;
        match self.funcs.get(id.0) {
            Some(Function::Host(f, name)) => {
                let (f, name) = (*f, name.clone());
                self.enter(HOST_COST, None, name, method)?;
                let out = f(self, host, args);
                self.exit(HOST_COST);
                out
            }
            Some(Function::Lua(proto, ups)) => {
                let (proto, ups) = (proto.clone(), ups.clone());
                self.run(host, proto, ups, args)
            }
            None => Err(self.error_here("attempt to call a collected function")),
        }
    }

    fn enter(
        &mut self,
        cost: usize,
        chunk: Option<Arc<str>>,
        name: Option<Arc<str>>,
        method: bool,
    ) -> Result<(), Error> {
        if self.depth + cost > MAX_CALL_WEIGHT {
            return Err(self.error_here("stack overflow"));
        }
        self.depth += cost;
        self.frames.push(CallInfo {
            chunk,
            line: 0,
            name,
            method,
        });
        Ok(())
    }

    fn exit(&mut self, cost: usize) {
        self.depth -= cost;
        self.frames.pop();
    }

    /// Runs a Lua function.
    fn run(
        &mut self,
        host: &mut H,
        proto: Arc<Proto>,
        ups: Arc<[u32]>,
        mut args: Vec<Value>,
    ) -> Result<Vec<Value>, Error> {
        let cost = CALL_COST + proto.height;
        self.enter(cost, Some(proto.chunk.clone()), None, false)?;
        let varargs = if args.len() > proto.params.len() && proto.vararg {
            args.split_off(proto.params.len())
        } else {
            Vec::new()
        };
        let mut frame = Frame {
            locals: (0..proto.captured.len())
                .map(|_| Slot::Value(Value::Nil))
                .collect(),
            ups,
            varargs,
            proto: proto.clone(),
        };
        let mut args = args.into_iter();
        for &slot in &proto.params {
            self.declare(&mut frame, slot, args.next().unwrap_or_default());
        }
        let flow = self.block(host, &mut frame, &proto.body);
        self.exit(cost);
        Ok(match flow? {
            Flow::Return(values) => values,
            _ => Vec::new(),
        })
    }

    /// Starts a local's life: a captured one gets a cell of its own.
    pub(crate) fn declare(&mut self, frame: &mut Frame, slot: u32, value: Value) {
        let i = slot as usize;
        frame.locals[i] = if frame.proto.captured[i] {
            Slot::Cell(self.cells.add(value))
        } else {
            Slot::Value(value)
        };
    }

    pub(crate) fn local(&self, frame: &Frame, slot: u32) -> Value {
        match &frame.locals[slot as usize] {
            Slot::Value(v) => v.clone(),
            Slot::Cell(c) => self.cell(*c),
        }
    }

    pub(crate) fn set_local(&mut self, frame: &mut Frame, slot: u32, value: Value) {
        match &mut frame.locals[slot as usize] {
            Slot::Value(v) => *v = value,
            Slot::Cell(c) => {
                let c = *c;
                self.set_cell(c, value);
            }
        }
    }

    pub(crate) fn cell(&self, c: u32) -> Value {
        self.cells.get(c).cloned().unwrap_or_default()
    }

    pub(crate) fn set_cell(&mut self, c: u32, value: Value) {
        if let Some(cell) = self.cells.get_mut(c) {
            *cell = value;
        }
    }
}

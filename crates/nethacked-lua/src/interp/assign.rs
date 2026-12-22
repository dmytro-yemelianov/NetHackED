//! Assignment, in the reference's order: the tables and keys of the targets,
//! then the values, then the stores from the last target to the first. A
//! target's table or key that is a plain local, and an upvalue table indexed
//! by a constant string, is read at the store, unless the statement assigns
//! that name.

use crate::ast::Expr;
use crate::error::Error;
use crate::state::Lua;
use crate::value::{Str, Value};

use super::Frame;

enum Operand {
    Ready(Value),
    Local(u32),
    Upvalue(u32),
}

enum Place<'a> {
    Local(u32),
    Upvalue(u32),
    Global(&'a Str),
    Index(Operand, Operand, &'a Expr),
}

impl<H> Lua<H> {
    pub(crate) fn assign(
        &mut self,
        host: &mut H,
        fr: &mut Frame,
        targets: &[Expr],
        exprs: &[Expr],
        line: u32,
    ) -> Result<(), Error> {
        let mut places = Vec::with_capacity(targets.len());
        for target in targets {
            places.push(match target {
                Expr::Local(slot, _) => Place::Local(*slot),
                Expr::Upvalue(i, _) => Place::Upvalue(*i),
                Expr::Global(name) => Place::Global(name),
                Expr::Index(obj, key, _) => {
                    let (o, k) = self.index_target(host, fr, (obj, key), targets)?;
                    Place::Index(o, k, obj)
                }
                _ => return Err(self.error_at(line, "cannot assign to this")),
            });
        }
        let mut values = self.expr_list(host, fr, exprs)?;
        values.resize(places.len(), Value::Nil);
        for (place, value) in places.into_iter().zip(values).rev() {
            match place {
                Place::Local(slot) => self.set_local(fr, slot, value),
                Place::Upvalue(i) => self.set_cell(fr.ups[i as usize], value),
                Place::Global(name) => {
                    let globals = self.globals();
                    self.set_line(line);
                    self.index_set(host, &globals, Value::Str(name.clone()), value)?;
                }
                Place::Index(o, k, obj) => {
                    let o = self.read(fr, o);
                    let k = self.read(fr, k);
                    self.set_line(line);
                    if !matches!(o, Value::Table(_) | Value::Userdata(_)) {
                        let msg = format!(
                            "attempt to index a {} value{}",
                            o.type_name(),
                            super::expr::describe(obj)
                        );
                        return Err(self.error_here(&msg));
                    }
                    self.index_set(host, &o, k, value)?;
                }
            }
        }
        Ok(())
    }

    /// The table and the key of the target `obj[key]`.
    fn index_target(
        &mut self,
        host: &mut H,
        fr: &mut Frame,
        (obj, key): (&Expr, &Expr),
        targets: &[Expr],
    ) -> Result<(Operand, Operand), Error> {
        let assigned = targets.iter().any(|t| same_name(t, obj));
        Ok(match obj {
            Expr::Local(slot, _) if !assigned => {
                (Operand::Local(*slot), self.operand(host, fr, key, targets)?)
            }
            Expr::Upvalue(i, _) if !assigned => {
                if matches!(key, Expr::Str(_)) {
                    (Operand::Upvalue(*i), self.operand(host, fr, key, targets)?)
                } else {
                    let k = self.operand(host, fr, key, targets)?;
                    (Operand::Ready(self.eval(host, fr, obj)?), k)
                }
            }
            _ => {
                let o = Operand::Ready(self.eval(host, fr, obj)?);
                (o, self.operand(host, fr, key, targets)?)
            }
        })
    }

    fn operand(
        &mut self,
        host: &mut H,
        fr: &mut Frame,
        e: &Expr,
        targets: &[Expr],
    ) -> Result<Operand, Error> {
        if let Expr::Local(slot, _) = e {
            if !targets.iter().any(|t| same_name(t, e)) {
                return Ok(Operand::Local(*slot));
            }
        }
        Ok(Operand::Ready(self.eval(host, fr, e)?))
    }

    fn read(&self, fr: &Frame, o: Operand) -> Value {
        match o {
            Operand::Ready(v) => v,
            Operand::Local(slot) => self.local(fr, slot),
            Operand::Upvalue(i) => self.cell(fr.ups[i as usize]),
        }
    }
}

/// Whether two expressions are the same local or upvalue.
fn same_name(a: &Expr, b: &Expr) -> bool {
    matches!(
        (a, b),
        (Expr::Local(x, _), Expr::Local(y, _)) | (Expr::Upvalue(x, _), Expr::Upvalue(y, _))
            if x == y
    )
}

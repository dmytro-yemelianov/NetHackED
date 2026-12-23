//! Assignment, in the reference's order: the tables and keys of the targets,
//! then the values, then the stores from the last target to the first. A
//! target's table or key that is a plain local, and an upvalue table indexed
//! by a constant string, is read at the store. A later target that assigns
//! that name makes a copy of it first (`lparser.c` `check_conflict`).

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
            if matches!(target, Expr::Local(..) | Expr::Upvalue(..)) {
                self.copy_conflicts(fr, &mut places, target);
            }
            places.push(match target {
                Expr::Local(slot, _) => Place::Local(*slot),
                Expr::Upvalue(i, _) => Place::Upvalue(*i),
                Expr::Global(name) => Place::Global(name),
                Expr::Index(obj, key, _) => {
                    let (o, k) = self.index_target(host, fr, (obj, key))?;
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
    ) -> Result<(Operand, Operand), Error> {
        Ok(match obj {
            Expr::Local(slot, _) => (Operand::Local(*slot), self.operand(host, fr, key)?),
            Expr::Upvalue(i, _) => {
                if matches!(key, Expr::Str(_)) {
                    (Operand::Upvalue(*i), self.operand(host, fr, key)?)
                } else {
                    let k = self.operand(host, fr, key)?;
                    (Operand::Ready(self.eval(host, fr, obj)?), k)
                }
            }
            _ => {
                let o = Operand::Ready(self.eval(host, fr, obj)?);
                (o, self.operand(host, fr, key)?)
            }
        })
    }

    fn operand(
        &mut self,
        host: &mut H,
        fr: &mut Frame,
        e: &Expr,
    ) -> Result<Operand, Error> {
        if let Expr::Local(slot, _) = e {
            return Ok(Operand::Local(*slot));
        }
        Ok(Operand::Ready(self.eval(host, fr, e)?))
    }

    /// The places before `target`, a local or an upvalue, take the value it
    /// has now in place of its name.
    fn copy_conflicts(&self, fr: &Frame, places: &mut [Place<'_>], target: &Expr) {
        for place in places {
            let Place::Index(o, k, _) = place else {
                continue;
            };
            for operand in [o, k] {
                let value = match (&*operand, target) {
                    (Operand::Local(x), Expr::Local(y, _)) if x == y => self.local(fr, *x),
                    (Operand::Upvalue(x), Expr::Upvalue(y, _)) if x == y => {
                        self.cell(fr.ups[*x as usize])
                    }
                    _ => continue,
                };
                *operand = Operand::Ready(value);
            }
        }
    }

    fn read(&self, fr: &Frame, o: Operand) -> Value {
        match o {
            Operand::Ready(v) => v,
            Operand::Local(slot) => self.local(fr, slot),
            Operand::Upvalue(i) => self.cell(fr.ups[i as usize]),
        }
    }
}

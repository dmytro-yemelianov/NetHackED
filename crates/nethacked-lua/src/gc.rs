//! Mark and sweep, run only between calls, when nothing lives on the Rust
//! stack.

use crate::state::{Function, Lua};
use crate::value::Value;

struct Marks {
    tables: Vec<bool>,
    funcs: Vec<bool>,
    cells: Vec<bool>,
    users: Vec<bool>,
    todo: Vec<Value>,
}

impl<H> Lua<H> {
    /// Frees what neither the globals nor a pinned value reaches. A host that
    /// keeps a `Value` across a collection (also inside a userdata) pins it.
    /// Does nothing while a call runs.
    pub fn collect(&mut self) {
        if !self.frames.is_empty() {
            return;
        }
        let mut m = Marks {
            tables: vec![false; self.tables.slots()],
            funcs: vec![false; self.funcs.slots()],
            cells: vec![false; self.cells.slots()],
            users: vec![false; self.users.slots()],
            todo: self.pinned.clone(),
        };
        m.todo.push(Value::Table(self.globals));
        m.todo.push(Value::Table(self.string_meta));
        m.todo.push(Value::Table(self.registry));
        while let Some(v) = m.todo.pop() {
            self.mark(&v, &mut m);
        }
        self.tables.sweep(&m.tables);
        self.funcs.sweep(&m.funcs);
        self.cells.sweep(&m.cells);
        self.users.sweep(&m.users);
    }

    fn mark(&self, v: &Value, m: &mut Marks) {
        match *v {
            Value::Table(t) if !std::mem::replace(&mut m.tables[t.0 as usize], true) => {
                if let Some(t) = self.tables.get(t.0) {
                    m.todo.extend(t.references().cloned());
                    m.todo.extend(t.meta.map(Value::Table));
                }
            }
            Value::Function(f) if !std::mem::replace(&mut m.funcs[f.0 as usize], true) => {
                let Some(Function::Lua(_, ups)) = self.funcs.get(f.0) else {
                    return;
                };
                for &c in ups.iter() {
                    if !std::mem::replace(&mut m.cells[c as usize], true) {
                        m.todo.extend(self.cells.get(c).cloned());
                    }
                }
            }
            Value::Userdata(u) if !std::mem::replace(&mut m.users[u.0 as usize], true) => {
                if let Some(u) = self.users.get(u.0) {
                    m.todo.extend(u.meta.map(Value::Table));
                }
            }
            _ => {}
        }
    }

    /// The numbers of live tables, functions, captured locals and userdata.
    pub fn live_objects(&self) -> [usize; 4] {
        [
            self.tables.live(),
            self.funcs.live(),
            self.cells.live(),
            self.users.live(),
        ]
    }
}

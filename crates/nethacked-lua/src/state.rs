//! The interpreter state and the host's side of it.

use std::any::Any;
use std::sync::Arc;

use crate::ast::Proto;
use crate::error::Error;
use crate::heap::Arena;
use crate::table::Table;
use crate::value::{FuncId, TableId, UserId, Value};

/// A host function: the interpreter, the host and the arguments give the
/// results. It may call back a Lua function it was given (`Lua::call`).
pub type HostFn<H> = fn(&mut Lua<H>, &mut H, Vec<Value>) -> Result<Vec<Value>, Error>;

pub(crate) enum Function<H> {
    /// A prototype and the cells of its upvalues.
    Lua(Arc<Proto>, Arc<[u32]>),
    /// A host function and the name it was registered with.
    Host(HostFn<H>, Option<Arc<str>>),
}

pub(crate) struct User {
    pub data: Box<dyn Any + Send>,
    pub meta: Option<TableId>,
}

/// One entry of the call stack; a host function has no chunk.
pub(crate) struct CallInfo {
    pub chunk: Option<Arc<str>>,
    pub line: u32,
    /// The name of a host function, for the text of its argument errors.
    pub name: Option<Arc<str>>,
    /// Called as `obj:name(...)`: C's argument errors do not count `self`.
    pub method: bool,
}

/// The default step limit of one call from the host.
const DEFAULT_STEPS: u64 = 10_000_000;

/// An interpreter over a host type `H`. One state loads several chunks in
/// turn; their globals stay.
pub struct Lua<H> {
    pub(crate) tables: Arena<Table>,
    pub(crate) funcs: Arena<Function<H>>,
    pub(crate) cells: Arena<Value>,
    pub(crate) users: Arena<User>,
    pub(crate) globals: TableId,
    /// The metatable of strings: its `__index` is the `string` library.
    pub(crate) string_meta: TableId,
    /// The host's metatables by name (C's registry), which no file can reach.
    pub(crate) registry: TableId,
    pub(crate) pinned: Vec<Value>,
    pub(crate) frames: Vec<CallInfo>,
    pub(crate) depth: usize,
    pub(crate) step_limit: u64,
    pub(crate) steps_left: u64,
}

impl<H> Default for Lua<H> {
    fn default() -> Self {
        Self::new()
    }
}

impl<H> Lua<H> {
    /// A state with the library opened.
    pub fn new() -> Lua<H> {
        let mut tables = Arena::default();
        let globals = TableId(tables.add(Table::default()));
        let string_meta = TableId(tables.add(Table::default()));
        let registry = TableId(tables.add(Table::default()));
        let mut lua = Lua {
            tables,
            funcs: Arena::default(),
            cells: Arena::default(),
            users: Arena::default(),
            globals,
            string_meta,
            registry,
            pinned: Vec::new(),
            frames: Vec::new(),
            depth: 0,
            step_limit: DEFAULT_STEPS,
            steps_left: DEFAULT_STEPS,
        };
        lua.open_libs();
        lua
    }

    /// The steps (statements, calls, loop turns, 64 bytes of a new string)
    /// that each call from the host may take.
    pub fn set_step_limit(&mut self, steps: u64) {
        self.step_limit = steps;
        self.steps_left = steps;
    }

    /// Parses a chunk and returns it as a function.
    pub fn load(&mut self, chunkname: &str, source: &[u8]) -> Result<Value, Error> {
        let proto = crate::parser::parse(chunkname, source)?;
        Ok(self.new_function(Function::Lua(proto, Arc::from([]))))
    }

    /// Loads a chunk and runs it.
    pub fn exec(
        &mut self,
        host: &mut H,
        chunkname: &str,
        source: &[u8],
    ) -> Result<Vec<Value>, Error> {
        let f = self.load(chunkname, source)?;
        self.call(host, &f, Vec::new())
    }

    /// Calls a function (or a value with `__call`).
    pub fn call(&mut self, host: &mut H, f: &Value, args: Vec<Value>) -> Result<Vec<Value>, Error> {
        if self.frames.is_empty() {
            self.steps_left = self.step_limit;
        }
        self.call_value(host, f, args)
    }

    pub fn globals(&self) -> Value {
        Value::Table(self.globals)
    }

    pub fn global(&self, name: &str) -> Value {
        self.get(&self.globals(), &Value::str(name))
    }

    pub fn set_global(&mut self, name: &str, value: Value) {
        let globals = self.globals();
        self.set(&globals, Value::str(name), value);
    }

    pub fn new_table(&mut self) -> Value {
        Value::Table(TableId(self.tables.add(Table::default())))
    }

    pub(crate) fn table(&self, id: TableId) -> Option<&Table> {
        self.tables.get(id.0)
    }

    /// Raw read; nil if `table` is not a table.
    pub fn get(&self, table: &Value, key: &Value) -> Value {
        match table {
            Value::Table(t) => self.table(*t).map_or(Value::Nil, |t| t.get(key)),
            _ => Value::Nil,
        }
    }

    /// Raw write; does nothing if `table` is not a table or the key is nil or
    /// NaN.
    pub fn set(&mut self, table: &Value, key: Value, value: Value) {
        if key.is_nil() || matches!(key, Value::Float(f) if f.is_nan()) {
            return;
        }
        if let Value::Table(t) = table {
            if let Some(t) = self.tables.get_mut(t.0) {
                t.set(key, value);
            }
        }
    }

    /// The raw length `#t`.
    pub fn len(&self, table: &Value) -> i64 {
        match table {
            Value::Table(t) => self.table(*t).map_or(0, Table::len),
            _ => 0,
        }
    }

    /// The pair after `key` in the order of `pairs`; nil starts.
    pub fn next(&self, table: &Value, key: &Value) -> Option<(Value, Value)> {
        match table {
            Value::Table(t) => self.table(*t)?.next(key).flatten(),
            _ => None,
        }
    }

    pub fn set_metatable(&mut self, table: &Value, meta: &Value) {
        let meta = match meta {
            Value::Table(m) => Some(*m),
            _ => None,
        };
        if let Value::Table(t) = table {
            if let Some(t) = self.tables.get_mut(t.0) {
                t.meta = meta;
            }
        }
    }

    pub fn function(&mut self, f: HostFn<H>) -> Value {
        self.new_function(Function::Host(f, None))
    }

    pub(crate) fn new_function(&mut self, f: Function<H>) -> Value {
        Value::Function(FuncId(self.funcs.add(f)))
    }

    /// Sets a host function as `table[name]`.
    pub fn register(&mut self, table: &Value, name: &str, f: HostFn<H>) {
        let f = self.new_function(Function::Host(f, Some(Arc::from(name))));
        self.set(table, Value::str(name), f);
    }

    /// C `luaL_newmetatable`: a table kept under the name of a type of host values.
    pub fn new_metatable(&mut self, name: &str) -> Value {
        let meta = self.new_table();
        let registry = Value::Table(self.registry);
        self.set(&registry, Value::str(name), meta.clone());
        meta
    }

    /// C `luaL_getmetatable`: the table of `new_metatable`; nil if there is none.
    pub fn metatable(&self, name: &str) -> Value {
        self.get(&Value::Table(self.registry), &Value::str(name))
    }

    /// A host value. `meta` is its metatable, a table whose `__index` holds the
    /// methods and whose `__add`, `__band`, ... are the operators.
    pub fn new_userdata(&mut self, data: impl Any + Send, meta: &Value) -> Value {
        let meta = match meta {
            Value::Table(m) => Some(*m),
            _ => None,
        };
        Value::Userdata(UserId(self.users.add(User {
            data: Box::new(data),
            meta,
        })))
    }

    pub fn userdata<T: Any>(&self, v: &Value) -> Option<&T> {
        match v {
            Value::Userdata(u) => self.users.get(u.0)?.data.downcast_ref(),
            _ => None,
        }
    }

    pub fn userdata_mut<T: Any>(&mut self, v: &Value) -> Option<&mut T> {
        match v {
            Value::Userdata(u) => self.users.get_mut(u.0)?.data.downcast_mut(),
            _ => None,
        }
    }

    /// Keeps a value and what it reaches alive across `collect`.
    pub fn pin(&mut self, v: &Value) {
        self.pinned.push(v.clone());
    }

    pub fn unpin(&mut self, v: &Value) {
        if let Some(i) = self.pinned.iter().rposition(|p| p == v) {
            self.pinned.remove(i);
        }
    }
}

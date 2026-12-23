//! Indexing and metamethods.

use crate::error::Error;
use crate::state::Lua;
use crate::value::{TableId, Value};

/// The longest chain of `__index` tables.
const MAX_CHAIN: usize = 100;

impl<H> Lua<H> {
    pub(crate) fn metatable_of(&self, v: &Value) -> Option<TableId> {
        match v {
            Value::Table(t) => self.table(*t)?.meta,
            Value::Userdata(u) => self.users.get(u.0)?.meta,
            Value::Str(_) => Some(self.string_meta),
            _ => None,
        }
    }

    pub(crate) fn metamethod(&self, v: &Value, name: &str) -> Value {
        match self.metatable_of(v) {
            Some(m) => self.get(&Value::Table(m), &Value::str(name)),
            None => Value::Nil,
        }
    }

    pub(crate) fn indexable(&self, v: &Value) -> bool {
        matches!(v, Value::Table(_)) || !self.metamethod(v, "__index").is_nil()
    }

    /// `obj[key]`.
    pub(crate) fn index(&mut self, host: &mut H, obj: &Value, key: &Value) -> Result<Value, Error> {
        let mut obj = obj.clone();
        for _ in 0..MAX_CHAIN {
            if let Value::Table(_) = obj {
                let v = self.get(&obj, key);
                if !v.is_nil() {
                    return Ok(v);
                }
            }
            let mm = self.metamethod(&obj, "__index");
            match mm {
                Value::Nil if matches!(obj, Value::Table(_)) => return Ok(Value::Nil),
                Value::Nil => {
                    let msg = format!("attempt to index a {} value", obj.type_name());
                    return Err(self.error_here(&msg));
                }
                Value::Function(_) => {
                    let out = self.call_value(host, &mm, vec![obj, key.clone()])?;
                    return Ok(out.into_iter().next().unwrap_or_default());
                }
                _ => obj = mm,
            }
        }
        Err(self.error_here("'__index' chain too long; possibly a loop"))
    }

    pub(crate) fn check_key(&self, key: &Value) -> Result<(), Error> {
        match key {
            Value::Nil => Err(self.error_here("table index is nil")),
            Value::Float(f) if f.is_nan() => Err(self.error_here("table index is NaN")),
            _ => Ok(()),
        }
    }

    /// `obj[key] = value`.
    pub(crate) fn index_set(
        &mut self,
        host: &mut H,
        obj: &Value,
        key: Value,
        value: Value,
    ) -> Result<(), Error> {
        let mut obj = obj.clone();
        for _ in 0..MAX_CHAIN {
            let is_table = matches!(obj, Value::Table(_));
            let mm = if is_table && !self.get(&obj, &key).is_nil() {
                Value::Nil
            } else {
                self.metamethod(&obj, "__newindex")
            };
            match mm {
                Value::Nil if is_table => {
                    self.check_key(&key)?;
                    self.charge(1)?;
                    self.set(&obj, key, value);
                    return Ok(());
                }
                Value::Nil => {
                    let msg = format!("attempt to index a {} value", obj.type_name());
                    return Err(self.error_here(&msg));
                }
                Value::Function(_) => {
                    self.call_value(host, &mm, vec![obj, key, value])?;
                    return Ok(());
                }
                _ => obj = mm,
            }
        }
        Err(self.error_here("'__newindex' chain too long; possibly a loop"))
    }
}

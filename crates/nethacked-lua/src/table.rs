//! Tables: an array part for keys `1..n`, then the other keys in the order
//! they were inserted. `next` walks them in that order on every platform.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::BuildHasherDefault;

use crate::value::{TableId, Value};

type Index = HashMap<Value, usize, BuildHasherDefault<DefaultHasher>>;

#[derive(Default)]
pub struct Table {
    arr: Vec<Value>,
    /// Keys outside the array part; a removed one keeps its place with a nil
    /// value, so `next` can go on from it.
    entries: Vec<(Value, Value)>,
    index: Index,
    dead: usize,
    pub meta: Option<TableId>,
}

impl Table {
    pub fn get(&self, key: &Value) -> Value {
        let key = key.clone().normalize_key();
        if let Value::Int(i) = key {
            if i >= 1 && (i as u64) <= self.arr.len() as u64 {
                return self.arr[i as usize - 1].clone();
            }
        }
        match self.index.get(&key) {
            Some(&p) => self.entries[p].1.clone(),
            None => Value::Nil,
        }
    }

    /// Sets a key that is neither nil nor NaN.
    pub fn set(&mut self, key: Value, value: Value) {
        let key = key.normalize_key();
        if let Value::Int(i) = key {
            if i >= 1 && (i as u64) <= self.arr.len() as u64 {
                self.arr[i as usize - 1] = value;
                return;
            }
            if i as u64 == self.arr.len() as u64 + 1 && !value.is_nil() {
                self.push(value);
                return;
            }
        }
        match self.index.get(&key) {
            Some(&p) => {
                let old_nil = self.entries[p].1.is_nil();
                match (old_nil, value.is_nil()) {
                    (false, true) => self.dead += 1,
                    (true, false) => self.dead -= 1,
                    _ => {}
                }
                self.entries[p].1 = value;
            }
            None if value.is_nil() => {}
            None => {
                if self.dead > self.entries.len() / 2 {
                    self.compact();
                }
                self.index.insert(key.clone(), self.entries.len());
                self.entries.push((key, value));
            }
        }
    }

    /// A positional item of a constructor: it stays in the array part even
    /// when nil, so `#` counts as the reference does.
    pub fn set_item(&mut self, i: i64, value: Value) {
        if i as u64 == self.arr.len() as u64 + 1 {
            self.push(value);
        } else {
            self.set(Value::Int(i), value);
        }
    }

    /// Appends at `arr.len() + 1` and moves the following keys from the rest.
    fn push(&mut self, value: Value) {
        let n = self.arr.len() as i64 + 1;
        self.remove_entry(n);
        self.arr.push(value);
        loop {
            let k = self.arr.len() as i64 + 1;
            match self.index.get(&Value::Int(k)) {
                Some(&p) if !self.entries[p].1.is_nil() => {
                    let v = self.entries[p].1.clone();
                    self.remove_entry(k);
                    self.arr.push(v);
                }
                _ => break,
            }
        }
    }

    fn remove_entry(&mut self, k: i64) {
        if let Some(p) = self.index.remove(&Value::Int(k)) {
            let dead_already = self.entries[p].1.is_nil();
            self.entries[p] = (Value::Nil, Value::Nil);
            if !dead_already {
                self.dead += 1;
            }
        }
    }

    fn compact(&mut self) {
        self.entries.retain(|(_, v)| !v.is_nil());
        self.index = self
            .entries
            .iter()
            .enumerate()
            .map(|(p, (k, _))| (k.clone(), p))
            .collect();
        self.dead = 0;
    }

    /// A border: `n` with `t[n]` not nil and `t[n + 1]` nil (or 0).
    pub fn len(&self) -> i64 {
        let n = self.arr.len();
        if n > 0 && self.arr[n - 1].is_nil() {
            // C `luaH_getn`: a lone nil at the end is stepped over first
            if n >= 2 && !self.arr[n - 2].is_nil() {
                return n as i64 - 1;
            }
            // binary search for a border inside the array part
            let (mut lo, mut hi) = (0, n);
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                if self.arr[mid - 1].is_nil() {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            return lo as i64;
        }
        let mut n = n as i64;
        while !self.get(&Value::Int(n + 1)).is_nil() {
            n += 1;
        }
        n
    }

    /// The pair after `key` (nil starts); `None` if the key is not in the
    /// table.
    pub fn next(&self, key: &Value) -> Option<Option<(Value, Value)>> {
        let key = key.clone().normalize_key();
        let start = match &key {
            Value::Nil => 0,
            Value::Int(i) if *i >= 1 && (*i as u64) <= self.arr.len() as u64 => *i as usize,
            k => self.arr.len() + self.index.get(k)? + 1,
        };
        for i in start..self.arr.len() {
            if !self.arr[i].is_nil() {
                return Some(Some((Value::Int(i as i64 + 1), self.arr[i].clone())));
            }
        }
        let from = start.saturating_sub(self.arr.len());
        let rest = self.entries.get(from..).unwrap_or(&[]);
        Some(rest.iter().find(|(_, v)| !v.is_nil()).cloned())
    }

    /// Every value the table holds, for the collector.
    pub fn references(&self) -> impl Iterator<Item = &Value> {
        self.arr
            .iter()
            .chain(self.entries.iter().flat_map(|(k, v)| [k, v]))
    }
}

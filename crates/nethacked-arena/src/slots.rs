//! A generational store that hands out the same keys as `slotmap::SlotMap`
//! in a game that is never saved, and that keeps its free list across a save.
//!
//! `slotmap` 1.1.1 does not serialize its free list: its deserializer rebuilds
//! one in ascending slot order, so a loaded game reuses slots in a different
//! order than the game that was never saved. Here the free list is explicit
//! (`free`, last in, first out) and is part of the serialized form.
//!
//! Rules copied from `slotmap::basic::SlotMap`:
//! - slot indices start at 1 (index 0 is a sentinel, never used);
//! - a new slot has version 1; removing bumps the version (wrapping), so a
//!   vacant slot has an even version; reuse sets `version | 1`;
//! - a removed index goes on top of the free list; insertion takes the top,
//!   and only when the list is empty does it append a fresh slot;
//! - iteration is in ascending slot index; `retain`, `clear` visit ascending
//!   and so free in ascending order.

use std::marker::PhantomData;
use std::ops::{Index, IndexMut};

use serde::{Deserialize, Deserializer, Serialize};
use slotmap::{Key, KeyData};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Slot<V> {
    version: u32,
    value: Option<V>,
}

#[derive(Deserialize)]
struct Raw<V> {
    slots: Vec<Slot<V>>,
    free: Vec<u32>,
}

/// Generational storage keyed by a `slotmap` key type.
#[derive(Debug, Clone, Serialize)]
pub struct Slots<K: Key, V> {
    /// Slot `i` here has key index `i + 1`.
    slots: Vec<Slot<V>>,
    /// Vacant key indices; the last is reused first.
    free: Vec<u32>,
    #[serde(skip)]
    _key: PhantomData<fn() -> K>,
}

impl<K: Key, V> Default for Slots<K, V> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
            _key: PhantomData,
        }
    }
}

impl<K: Key, V: PartialEq> PartialEq for Slots<K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.slots == other.slots && self.free == other.free
    }
}

impl<'de, K: Key, V: Deserialize<'de>> Deserialize<'de> for Slots<K, V> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let raw = Raw::<V>::deserialize(deserializer)?;
        if raw.slots.len() >= u32::MAX as usize {
            return Err(D::Error::custom("too many slots"));
        }
        let mut listed = vec![false; raw.slots.len()];
        for &idx in &raw.free {
            let pos = (idx as usize)
                .checked_sub(1)
                .filter(|pos| *pos < raw.slots.len())
                .ok_or_else(|| D::Error::custom("free slot out of range"))?;
            if raw.slots[pos].value.is_some() || std::mem::replace(&mut listed[pos], true) {
                return Err(D::Error::custom(
                    "free list names an occupied or repeated slot",
                ));
            }
        }
        for (slot, listed) in raw.slots.iter().zip(&listed) {
            if slot.value.is_none() != *listed || slot.value.is_some() != (slot.version % 2 == 1) {
                return Err(D::Error::custom("slot disagrees with the free list"));
            }
        }
        Ok(Self {
            slots: raw.slots,
            free: raw.free,
            _key: PhantomData,
        })
    }
}

fn key_of<K: Key>(idx: u32, version: u32) -> K {
    KeyData::from_ffi((u64::from(version) << 32) | u64::from(idx)).into()
}

impl<K: Key, V> Slots<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.slots.len() - self.free.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn pos(&self, key: K) -> Option<usize> {
        let raw = key.data().as_ffi();
        let (idx, version) = (raw as u32, (raw >> 32) as u32);
        let pos = (idx as usize).checked_sub(1)?;
        let slot = self.slots.get(pos)?;
        (slot.value.is_some() && slot.version == version).then_some(pos)
    }

    pub fn contains_key(&self, key: K) -> bool {
        self.pos(key).is_some()
    }

    pub fn get(&self, key: K) -> Option<&V> {
        self.slots[self.pos(key)?].value.as_ref()
    }

    pub fn get_mut(&mut self, key: K) -> Option<&mut V> {
        let pos = self.pos(key)?;
        self.slots[pos].value.as_mut()
    }

    pub fn insert(&mut self, value: V) -> K {
        if let Some(idx) = self.free.pop() {
            let slot = &mut self.slots[idx as usize - 1];
            slot.version |= 1;
            slot.value = Some(value);
            return key_of(idx, slot.version);
        }
        assert!(self.slots.len() < u32::MAX as usize - 1, "Slots is full");
        self.slots.push(Slot {
            version: 1,
            value: Some(value),
        });
        key_of(self.slots.len() as u32, 1)
    }

    fn vacate(&mut self, pos: usize) -> Option<V> {
        let slot = &mut self.slots[pos];
        let value = slot.value.take()?;
        slot.version = slot.version.wrapping_add(1);
        self.free.push(pos as u32 + 1);
        Some(value)
    }

    pub fn remove(&mut self, key: K) -> Option<V> {
        let pos = self.pos(key)?;
        self.vacate(pos)
    }

    /// Visits slots in ascending index and removes those `keep` rejects.
    pub fn retain(&mut self, mut keep: impl FnMut(K, &mut V) -> bool) {
        for pos in 0..self.slots.len() {
            let slot = &mut self.slots[pos];
            let key = key_of(pos as u32 + 1, slot.version);
            let reject = slot.value.as_mut().is_some_and(|value| !keep(key, value));
            if reject {
                self.vacate(pos);
            }
        }
    }

    /// Removes everything, ascending, so the last slot is reused first.
    pub fn clear(&mut self) {
        self.retain(|_, _| false);
    }

    pub fn iter(&self) -> Iter<'_, K, V> {
        Iter {
            inner: self.slots.iter().enumerate(),
            _key: PhantomData,
        }
    }

    pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
        IterMut {
            inner: self.slots.iter_mut().enumerate(),
            _key: PhantomData,
        }
    }

    pub fn keys(&self) -> impl Iterator<Item = K> + '_ {
        self.iter().map(|(key, _)| key)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> + '_ {
        self.slots.iter().filter_map(|slot| slot.value.as_ref())
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> + '_ {
        self.slots.iter_mut().filter_map(|slot| slot.value.as_mut())
    }
}

/// Ascending-slot iterator; a named type so that it holds the borrow only while it lives.
pub struct Iter<'a, K, V> {
    inner: std::iter::Enumerate<std::slice::Iter<'a, Slot<V>>>,
    _key: PhantomData<fn() -> K>,
}

impl<'a, K: Key, V> Iterator for Iter<'a, K, V> {
    type Item = (K, &'a V);
    fn next(&mut self) -> Option<Self::Item> {
        self.inner.find_map(|(pos, slot)| {
            Some((key_of(pos as u32 + 1, slot.version), slot.value.as_ref()?))
        })
    }
}

pub struct IterMut<'a, K, V> {
    inner: std::iter::Enumerate<std::slice::IterMut<'a, Slot<V>>>,
    _key: PhantomData<fn() -> K>,
}

impl<'a, K: Key, V> Iterator for IterMut<'a, K, V> {
    type Item = (K, &'a mut V);
    fn next(&mut self) -> Option<Self::Item> {
        self.inner.find_map(|(pos, slot)| {
            Some((key_of(pos as u32 + 1, slot.version), slot.value.as_mut()?))
        })
    }
}

impl<K: Key, V> Index<K> for Slots<K, V> {
    type Output = V;
    fn index(&self, key: K) -> &V {
        self.get(key).expect("invalid Slots key used")
    }
}

impl<K: Key, V> IndexMut<K> for Slots<K, V> {
    fn index_mut(&mut self, key: K) -> &mut V {
        self.get_mut(key).expect("invalid Slots key used")
    }
}

impl<'a, K: Key, V> IntoIterator for &'a Slots<K, V> {
    type Item = (K, &'a V);
    type IntoIter = Iter<'a, K, V>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, K: Key, V> IntoIterator for &'a mut Slots<K, V> {
    type Item = (K, &'a mut V);
    type IntoIter = IterMut<'a, K, V>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

#[cfg(test)]
mod tests;

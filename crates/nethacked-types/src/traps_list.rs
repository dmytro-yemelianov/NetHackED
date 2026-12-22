//! The traps of a level, in C's `gf.ftrap` order.

use serde::{Deserialize, Serialize};

use crate::{Coord, TrapRecord};

/// One trap to a square, the newest first as C links them; saved in order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Traps(Vec<TrapRecord>);

impl Traps {
    fn position(&self, at: &Coord) -> Option<usize> {
        self.0.iter().position(|t| t.coord == *at)
    }

    pub fn get(&self, at: &Coord) -> Option<&TrapRecord> {
        self.0.iter().find(|t| t.coord == *at)
    }

    pub fn get_mut(&mut self, at: &Coord) -> Option<&mut TrapRecord> {
        self.0.iter_mut().find(|t| t.coord == *at)
    }

    /// Puts `trap` at `at` and answers the one it displaced: C `maketrap`
    /// reuses a square's trap where it stands in the list, and links a new
    /// one at the head.
    // C: trap.c maketrap
    pub fn insert(&mut self, at: Coord, mut trap: TrapRecord) -> Option<TrapRecord> {
        trap.coord = at;
        match self.position(&at) {
            Some(i) => Some(std::mem::replace(&mut self.0[i], trap)),
            None => {
                self.0.insert(0, trap);
                None
            }
        }
    }

    pub fn remove(&mut self, at: &Coord) -> Option<TrapRecord> {
        self.position(at).map(|i| self.0.remove(i))
    }

    pub fn contains_key(&self, at: &Coord) -> bool {
        self.position(at).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Coord, &TrapRecord)> {
        self.0.iter().map(|t| (&t.coord, t))
    }

    pub fn keys(&self) -> impl Iterator<Item = &Coord> {
        self.0.iter().map(|t| &t.coord)
    }

    pub fn values(&self) -> impl Iterator<Item = &TrapRecord> {
        self.0.iter()
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut TrapRecord> {
        self.0.iter_mut()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::ops::Index<&Coord> for Traps {
    type Output = TrapRecord;

    /// Panics where no trap is, as a map does.
    fn index(&self, at: &Coord) -> &TrapRecord {
        &self.0[self.position(at).expect("a trap at the square")]
    }
}

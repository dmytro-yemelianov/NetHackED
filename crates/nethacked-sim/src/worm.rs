//! Long worms (C worm.c). X1 wrote the state; L1 fills the rest.

use nethacked_data::attack_tables::MAX_NUM_WORMS;
use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

/// C `wheads[]`, `wtails[]` and `wgrowtime[]` (worm.c:77): the tails of the
/// long worms of a level, by `wormno`. `segments[n]` is C's chain of worm
/// `n` from `wheads[n]` (the head's own square) to `wtails[n]` (the tail
/// end), empty for a number in no use. Saved with the level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Worms {
    /// The squares of each worm's segments, head first.
    pub segments: Vec<Vec<Coord>>,
    /// C `wgrowtime`: the turn each worm grows next (0 for none).
    pub growtime: Vec<i64>,
}

impl Default for Worms {
    fn default() -> Self {
        let n = MAX_NUM_WORMS as usize;
        Self {
            segments: vec![Vec::new(); n],
            growtime: vec![0; n],
        }
    }
}

impl Worms {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

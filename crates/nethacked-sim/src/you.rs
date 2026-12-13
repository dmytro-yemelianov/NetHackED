//! The fields of C's `struct you` (you.h) that say who holds the hero and
//! whether she hides. Monsters read them from M5a on; M5b (holding,
//! engulfing) and M7 (a hero who hides) set them.

use nethacked_arena::ActorId;
use serde::{Deserialize, Serialize};

use crate::world::SimulationWorld;

/// C `u.ustuck`, `u.uswallow`, `u.uundetected`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct You {
    /// C `u.ustuck`: the monster that holds the hero, or that she holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ustuck: Option<ActorId>,
    /// C `u.uswallow`: she is inside of `ustuck`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uswallow: bool,
    /// C `u.uundetected`: she hides, in the form of a hider.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uundetected: bool,
}

impl You {
    /// Whether nobody holds her and she does not hide: not saved then.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl SimulationWorld {
    /// C `engulfing_u(mon)`: the hero is inside of `mon`.
    // C: monst.h engulfing_u
    pub fn engulfing_u(&self, mon: ActorId) -> bool {
        self.you.uswallow && self.you.ustuck == Some(mon)
    }
}

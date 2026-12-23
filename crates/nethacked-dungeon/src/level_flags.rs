//! C `struct levelflags` (rm.h): what a level holds and what it forbids.

use serde::{Deserialize, Serialize};

/// C `struct levelflags` (rm.h:430): the hints about what is on the level. `noteleport` and
/// `shortsighted` are the level's own `no_teleport` and `shortsighted`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelFlags {
    pub has_shop: bool,
    pub has_vault: bool,
    pub has_zoo: bool,
    pub has_court: bool,
    pub has_morgue: bool,
    pub has_beehive: bool,
    pub has_barracks: bool,
    pub has_temple: bool,
    pub has_swamp: bool,
    /// `has_town` (rm.h:456): the level contains a town.
    pub has_town: bool,
    /// `sokoban_rules` (rm.h:451), C's `Sokoban`: the puzzle is not solved.
    #[serde(default)]
    pub sokoban_rules: bool,
    #[serde(default)]
    pub hardfloor: bool,
    #[serde(default)]
    pub is_cavernous_lev: bool,
    #[serde(default)]
    pub arboreal: bool,
    #[serde(default)]
    pub graveyard: bool,
    #[serde(default)]
    pub temperature: i8,
    #[serde(default)]
    pub nfountains: u8,
    #[serde(default)]
    pub nsinks: u8,
}

impl LevelFlags {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

//! C `struct levelflags` (rm.h): what a level holds and what it forbids.

use serde::{Deserialize, Serialize};

/// C `struct levelflags` (rm.h:430): the hints about what is on the level. `noteleport` and
/// `shortsighted` are the level's own `no_teleport` and `shortsighted`. The default is a new
/// level's (mklev.c `clear_level_structures`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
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
    pub sokoban_rules: bool,
    pub hardfloor: bool,
    pub is_cavernous_lev: bool,
    pub arboreal: bool,
    pub graveyard: bool,
    pub temperature: i8,
    pub nfountains: u8,
    pub nsinks: u8,
    /// `is_maze_lev`: the level is a maze.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_maze_lev: bool,
    /// `corrmaze`: the maze uses corridors rather than rooms.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub corrmaze: bool,
    /// `noautosearch`: automatic searching is off.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub noautosearch: bool,
    /// `fumaroles`: lava emits poison gas at random.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fumaroles: bool,
    /// `stormy`: clouds make lightning at random.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stormy: bool,
    /// `premapped`: the map is known on arrival (sp_lev.c).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub premapped: bool,
    /// `wizard_bones`: the level came from a wizard's bones.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wizard_bones: bool,
    /// `nommap`: no magic mapping.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub nommap: bool,
    /// `rndmongen`: random monsters are made. True on a new level.
    #[serde(skip_serializing_if = "Clone::clone")]
    pub rndmongen: bool,
    /// `deathdrops`: monsters leave corpses and drops. True on a new level.
    #[serde(skip_serializing_if = "Clone::clone")]
    pub deathdrops: bool,
    /// `hero_memory`: the hero remembers what she saw. True on a new level.
    #[serde(skip_serializing_if = "Clone::clone")]
    pub hero_memory: bool,
    /// `stasis_until`: the move a wand of stasis lasts to. Of a level she is
    /// away from: the moves it had left when she went.
    #[serde(skip_serializing_if = "is_zero")]
    pub stasis_until: i64,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

impl Default for LevelFlags {
    // C: mklev.c clear_level_structures
    fn default() -> Self {
        Self {
            has_shop: false,
            has_vault: false,
            has_zoo: false,
            has_court: false,
            has_morgue: false,
            has_beehive: false,
            has_barracks: false,
            has_temple: false,
            has_swamp: false,
            has_town: false,
            sokoban_rules: false,
            hardfloor: false,
            is_cavernous_lev: false,
            arboreal: false,
            graveyard: false,
            temperature: 0,
            nfountains: 0,
            nsinks: 0,
            is_maze_lev: false,
            corrmaze: false,
            noautosearch: false,
            fumaroles: false,
            stormy: false,
            premapped: false,
            wizard_bones: false,
            nommap: false,
            rndmongen: true,
            deathdrops: true,
            hero_memory: true,
            stasis_until: 0,
        }
    }
}

impl LevelFlags {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

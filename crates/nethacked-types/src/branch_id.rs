//! The dungeon's branches and a place in one.

use serde::{Deserialize, Serialize};

/// Canonical NetHack dungeon branch taxonomy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BranchId {
    DungeonsOfDoom = 0,
    Gehennom = 1,
    GnomishMines = 2,
    Quest = 3,
    Sokoban = 4,
    FortLudios = 5,
    VladsTower = 6,
    /// The endgame: C's Elemental Planes, the Astral Plane the last of them.
    ElementalPlanes = 7,
    Tutorial = 8,
    /// A level of the Dungeons of Doom in C, its own branch here.
    RogueLevel = 9,
    /// Three levels of Gehennom in C, their own branch here.
    WizardsTower = 10,
}

impl BranchId {
    /// Every branch in the order of its number, `branch as u8`: C's `dnum`
    /// but for the two the engine has that C does not.
    pub const ALL: [BranchId; 11] = [
        BranchId::DungeonsOfDoom,
        BranchId::Gehennom,
        BranchId::GnomishMines,
        BranchId::Quest,
        BranchId::Sokoban,
        BranchId::FortLudios,
        BranchId::VladsTower,
        BranchId::ElementalPlanes,
        BranchId::Tutorial,
        BranchId::RogueLevel,
        BranchId::WizardsTower,
    ];
}

/// Discrete branch coordinate: (BranchId, LevelWithinBranch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BranchCoord {
    pub branch: BranchId,
    pub depth: usize,
}

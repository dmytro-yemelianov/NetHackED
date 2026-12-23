//! The dungeon's branches and a place in one.

use serde::{Deserialize, Serialize};

/// Canonical NetHack dungeon branch taxonomy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BranchId {
    DungeonsOfDoom,
    GnomishMines,
    Sokoban,
    Gehennom,
    AstralPlane,
    Quest,
    WizardsTower,
    VladsTower,
    FortLudios,
    RogueLevel,
}

/// Discrete branch coordinate: (BranchId, LevelWithinBranch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BranchCoord {
    pub branch: BranchId,
    pub depth: usize,
}

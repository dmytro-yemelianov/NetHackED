//! The dungeon's branches and a place in one.

use serde::{Deserialize, Serialize};

/// The dungeons of the game, each with C's `dnum` (dat/dungeon.lua).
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
}

impl BranchId {
    /// Every branch in the order of its number, C's `dnum`.
    pub const ALL: [BranchId; 9] = [
        BranchId::DungeonsOfDoom,
        BranchId::Gehennom,
        BranchId::GnomishMines,
        BranchId::Quest,
        BranchId::Sokoban,
        BranchId::FortLudios,
        BranchId::VladsTower,
        BranchId::ElementalPlanes,
        BranchId::Tutorial,
    ];
}

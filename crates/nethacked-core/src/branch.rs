//! Dungeon branch topology and entrance mechanics.
//!
//! Modeled in Lean 4 (`NetMechanics.Branch`).

use nethacked_types::{BranchCoord, BranchId};

/// Main dungeon entrance depth for a given branch.
pub const fn branch_entrance_depth(b: BranchId) -> usize {
    match b {
        BranchId::DungeonsOfDoom => 1,
        BranchId::GnomishMines => 3,
        BranchId::Sokoban => 4,
        BranchId::Gehennom => 5,
        BranchId::Quest => 4,
        BranchId::ElementalPlanes => 1,
        BranchId::WizardsTower => 3,
        BranchId::VladsTower => 3,
        BranchId::FortLudios => 1,
        BranchId::RogueLevel => 1,
        BranchId::Tutorial => 1,
    }
}

/// Maximum depth of a given branch.
pub const fn branch_max_depth(b: BranchId) -> usize {
    match b {
        BranchId::DungeonsOfDoom => 5,
        BranchId::GnomishMines => 5,
        BranchId::Sokoban => 3,
        BranchId::Gehennom => 20,
        BranchId::ElementalPlanes => 5,
        BranchId::Quest => 3,
        BranchId::WizardsTower => 3,
        BranchId::VladsTower => 3,
        BranchId::FortLudios => 1,
        BranchId::RogueLevel => 1,
        // C: dat/dungeon.lua "The Tutorial", tut-1 and tut-2
        BranchId::Tutorial => 2,
    }
}

/// Enter a branch from the main dungeon stack at `main_depth`.
pub fn enter_branch(b: BranchId, main_depth: usize) -> Option<BranchCoord> {
    if main_depth == branch_entrance_depth(b) {
        Some(BranchCoord {
            branch: b,
            depth: 1,
        })
    } else {
        None
    }
}

/// Return to the parent branch (Dungeons of Doom) from a branch's top level.
pub fn exit_branch(bc: BranchCoord) -> Option<BranchCoord> {
    if bc.depth == 1 {
        Some(BranchCoord {
            branch: BranchId::DungeonsOfDoom,
            depth: branch_entrance_depth(bc.branch),
        })
    } else {
        None
    }
}

/// C `depth(lev)`: how many levels below the surface the `level`-th level of
/// branch `b` lies, counted from the branch's entry. Not modelled (M6b): the
/// branches' places of this game, so the entries are
/// [`branch_entrance_depth`]'s; and the ways into the towers, the Rogue level
/// and Fort Ludios, which no stairs of the engine lead to.
// C: dungeon.c depth
pub const fn level_depth(b: BranchId, level: usize) -> i32 {
    let (from, level) = (branch_entrance_depth(b), level as i32);
    match b {
        BranchId::DungeonsOfDoom | BranchId::RogueLevel => level,
        // not modelled: the tutorial, which no way leads to (M6b card D1)
        BranchId::Tutorial => level,
        // a stair down
        BranchId::GnomishMines | BranchId::Gehennom => from as i32 + level,
        // a portal stays on its depth
        BranchId::Quest | BranchId::FortLudios => from as i32 + level - 1,
        // a stair up, and up again
        BranchId::Sokoban => from as i32 - level,
        // the towers are entered from Gehennom
        BranchId::WizardsTower => level_depth(BranchId::Gehennom, from) + level - 1,
        BranchId::VladsTower => level_depth(BranchId::Gehennom, from) - level,
        // above the surface: Earth at -1, and the Astral Plane at the top
        BranchId::ElementalPlanes => level - 6,
    }
}

/// The number C gives a level on the status line, in the overview and on the
/// end screens: its depth, but the quest and Fort Ludios count from 1. Not
/// modelled (M7): the names of the endgame's planes, which count from 1 too.
// C: end.c really_done
pub const fn shown_level(b: BranchId, level: usize) -> i32 {
    match b {
        BranchId::Quest | BranchId::FortLudios | BranchId::ElementalPlanes => level as i32,
        _ => level_depth(b, level),
    }
}

/// C `builds_up(lev)`: whether the hero climbs from the branch's entry.
// C: dungeon.c builds_up
pub const fn builds_up(b: BranchId) -> bool {
    matches!(b, BranchId::Sokoban | BranchId::VladsTower)
}

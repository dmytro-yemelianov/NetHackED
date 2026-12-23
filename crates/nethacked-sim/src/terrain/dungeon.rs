//! What C's dungeon.c knows of the level the hero is on, card H0.

use nethacked_arena::DLevel;
use nethacked_core::branch::builds_up;
use nethacked_core::{branch_max_depth, is_sanctum_accessible};
use nethacked_types::{BranchId, Coord, Tile};

use crate::actions::stairs::SANCTUM_DEPTH;
use crate::world::SimulationWorld;

/// The quest's `qlocate_level` in the engine's Quest: home, locate, goal.
const QLOCATE_DLEVEL: usize = 2;

/// How many levels the branch `b` has by the engine's constants: the answer while the dungeon
/// is not made.
pub(crate) fn dunlevs_in_dungeon(b: BranchId) -> usize {
    match b {
        // the engine's Gehennom ends at the sanctum, below the level of the
        // vibrating square
        BranchId::Gehennom => SANCTUM_DEPTH,
        _ => branch_max_depth(b),
    }
}

impl SimulationWorld {
    /// C `dunlevs_in_dungeon(lev)`: how many levels the branch `b` has.
    // C: dungeon.c dunlevs_in_dungeon
    pub(crate) fn dunlevs_in_dungeon(&self, b: BranchId) -> usize {
        match self.made_dungeon() {
            Some(d) => d.dungeons[b as usize].num_dunlevs as usize,
            None => dunlevs_in_dungeon(b),
        }
    }

    /// C `dunlev(&u.uz)`: the number of the hero's level in its branch.
    // C: dungeon.c dunlev
    pub(crate) fn dunlev(&self) -> usize {
        self.depth
    }

    /// C `Invocation_lev(&u.uz)`: the level above the sanctum.
    // C: dungeon.c Invocation_lev
    pub(crate) fn invocation_lev(&self) -> bool {
        if let Some(d) = self.made_dungeon() {
            return d.invocation_lev(self.u_uz());
        }
        self.current_branch == BranchId::Gehennom && self.dunlev() == SANCTUM_DEPTH - 1
    }

    /// C `invocation_pos(x, y)`: the place where the hero opens the way to
    /// the sanctum.
    // C: hack.c invocation_pos
    pub(crate) fn invocation_pos(&self, at: Coord) -> bool {
        self.invocation_lev() && self.vibrating_square == Some(at)
    }

    /// C `Can_dig_down(&u.uz)`: no hard floor, and a level below.
    // C: dungeon.c Can_dig_down
    pub(crate) fn can_dig_down(&self) -> bool {
        !self.level.flags.hardfloor && !self.is_botlevel() && !self.invocation_lev()
    }

    /// C `Can_fall_thru(&u.uz)`: [`Self::can_dig_down`], or the castle, whose
    /// trap doors lead to the Valley. The engine has a castle only in a made dungeon.
    // C: dungeon.c Can_fall_thru
    pub(crate) fn can_fall_thru(&self) -> bool {
        self.can_dig_down() || self.Is_stronghold()
    }

    /// C `has_ceiling(&u.uz)`.
    // not modelled: Is_earthlevel, the one plane with a ceiling (M6c)
    // C: dungeon.c has_ceiling
    pub(crate) fn has_ceiling(&self) -> bool {
        !self.in_endgame()
    }

    /// C `On_ladder(x, y)`.
    // C: stairs.c On_ladder
    pub(crate) fn on_ladder(&self, at: Coord) -> bool {
        matches!(self.level.get_tile(at), Tile::Ladder { .. })
    }

    /// C `dng_bottom(lev)`: the lowest level of the branch `b` a hole may
    /// lead to. The engine counts a branch from its entry, so the lowest level
    /// of one that climbs is 1, which is C's last `dunlev`. When the hero has
    /// not been past the quest's `qlocate_level` no hole leads past
    /// it; before the invocation none leads to the sanctum.
    // C: trap.c dng_bottom
    pub(crate) fn dng_bottom(&self, b: BranchId) -> usize {
        let bottom = self.dunlevs_in_dungeon(b);
        if let Some(d) = self.made_dungeon() {
            let lev = DLevel {
                dnum: b as i16,
                dlevel: bottom as i16,
            };
            let qlocate = d.topology.qlocate_level.dlevel;
            // C dunlev_reached
            if self.In_quest(lev) && d.def(lev).dunlev_ureached < qlocate {
                return qlocate as usize;
            }
            let shut = d.in_hell(lev) && !is_sanctum_accessible(self.ritual_progress);
            return bottom - usize::from(shut);
        }
        match b {
            BranchId::Quest => {
                let left = self.stored_levels.iter().map(|&((b, d), _)| (b, d));
                let seen = left.chain([(self.current_branch, self.dunlev())]);
                let quest = seen.filter(|(b, _)| *b == BranchId::Quest).map(|(_, d)| d);
                // C dunlev_reached
                match quest.max().is_some_and(|reached| reached < QLOCATE_DLEVEL) {
                    true => QLOCATE_DLEVEL,
                    false => bottom,
                }
            }
            b if builds_up(b) => 1,
            BranchId::Gehennom if !is_sanctum_accessible(self.ritual_progress) => bottom - 1,
            _ => bottom,
        }
    }

    /// The engine's number of the level under this one, C's `u.uz.dlevel + 1`:
    /// a branch that climbs is counted down.
    pub(crate) fn level_below(&self) -> usize {
        match self.counts_up(self.current_branch) {
            true => self.depth - 1,
            false => self.depth + 1,
        }
    }

    /// C `hole_destination()`: the level a new hole leads to, three in
    /// four that it is the next one: C's `dst.dnum` and `dst.dlevel`.
    // C: trap.c hole_destination
    pub(crate) fn hole_destination(&mut self) -> (i16, i16) {
        let up = self.counts_up(self.current_branch);
        let (bottom, mut dlevel) = (self.dng_bottom(self.current_branch), self.dunlev());
        let below = match up {
            true => dlevel.saturating_sub(bottom),
            false => bottom.saturating_sub(dlevel),
        };
        for _ in 0..below {
            dlevel = if up { dlevel - 1 } else { dlevel + 1 };
            if self.rn2(4) != 0 {
                break;
            }
        }
        (self.current_branch as i16, dlevel as i16)
    }

    /// C `clamp_hole_destination(dlev)`: the furthest level the hero should be
    /// able to fall to.
    // C: trap.c clamp_hole_destination
    pub(crate) fn clamp_hole_destination(&self, (branch, dlevel): (BranchId, usize)) -> usize {
        let bottom = self.dng_bottom(branch);
        match self.counts_up(branch) {
            true => dlevel.max(bottom),
            false => dlevel.min(bottom),
        }
    }
}

//! How hard the place is (C `dungeon.c`): the number monster and object
//! creation read instead of the depth.

use nethacked_core::{builds_up, level_depth};
use nethacked_data::Prop;
use nethacked_types::BranchId;

use crate::actions::stairs::SANCTUM_DEPTH;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `level_difficulty()` with `u.uz` the `level`-th level of `branch`,
    /// counted from the branch's entry: the depth below the surface; in a
    /// branch that builds up, the way down to its entry and up again; with
    /// the Amulet, the deepest level reached.
    // C: dungeon.c level_difficulty
    pub(crate) fn level_difficulty(&self, branch: BranchId, level: usize) -> i32 {
        let res = if let Some(d) = self.made_dungeon() {
            let lev = nethacked_arena::DLevel {
                dnum: branch as i16,
                dlevel: level as i16,
            };
            self.made_difficulty(d, lev)
        } else if branch == BranchId::ElementalPlanes {
            // C In_endgame: depth(&sanctum_level) + u.ulevel / 2
            level_depth(BranchId::Gehennom, SANCTUM_DEPTH) + self.hero_level() as i32 / 2
        } else if self.hero_has_amulet() {
            self.deepest_lev_reached(false, branch, level)
        } else if builds_up(branch) {
            // C: 2 * (entry_lev - u.uz.dlevel + 1), and the first level here
            // is C's entry_lev
            level_depth(branch, level) + 2 * level as i32
        } else {
            level_depth(branch, level)
        };
        // ring of aggravate monster
        if self.uprop(Prop::AggravateMonster).extrinsic == 0 {
            res
        } else if res > 25 {
            50
        } else {
            res * 2
        }
    }

    /// `level_difficulty`'s depth of a made dungeon, before the ring of aggravate monster.
    // C: dungeon.c level_difficulty
    fn made_difficulty(&self, d: &crate::dungeon::Dungeon, lev: nethacked_arena::DLevel) -> i32 {
        if lev.dnum == d.topology.astral_level.dnum {
            d.depth(d.topology.sanctum_level) + self.hero_level() as i32 / 2
        } else if self.hero_has_amulet() {
            d.deepest_lev_reached(false)
        } else if d.builds_up(lev) {
            d.depth(lev) + 2 * i32::from(d.def(lev).entry_lev - lev.dlevel + 1)
        } else {
            d.depth(lev)
        }
    }

    /// [`Self::level_difficulty`] of the level the hero is on.
    // C: dungeon.c level_difficulty
    pub(crate) fn hero_level_difficulty(&self) -> i32 {
        self.level_difficulty(self.current_branch, self.depth)
    }

    /// The greatest depth below the surface of the levels the hero has been
    /// on, the one at `level` of `branch` included. `noquest` leaves out the
    /// Quest, which is no way down but a way home.
    // C: dungeon.c deepest_lev_reached
    pub(crate) fn deepest_lev_reached(&self, noquest: bool, branch: BranchId, level: usize) -> i32 {
        if let Some(d) = self.made_dungeon() {
            return d.deepest_lev_reached(noquest);
        }
        let left = self.stored_levels.iter().map(|&(at, _)| at);
        left.chain([(branch, level)])
            .filter(|&(branch, _)| !(noquest && branch == BranchId::Quest))
            .map(|(branch, level)| level_depth(branch, level))
            .fold(0, i32::max)
    }
}

#[cfg(all(test, feature = "oracle"))]
#[path = "difficulty_tests.rs"]
mod tests;

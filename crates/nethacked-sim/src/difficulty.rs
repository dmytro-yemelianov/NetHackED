//! How hard the place is (C `dungeon.c`): the number monster and object
//! creation read instead of the depth.

use nethacked_data::Prop;
use nethacked_types::BranchId;

use crate::dungeon::d_level;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `level_difficulty()` with `u.uz` the level `level` of `branch`: the
    /// depth below the surface; in a branch that builds up, the way down to its
    /// entry and up again; with the Amulet, the deepest level reached.
    // C: dungeon.c level_difficulty
    pub(crate) fn level_difficulty(&self, branch: BranchId, level: usize) -> i32 {
        let (d, lev) = (&self.dungeon, d_level((branch, level)));
        let res = if lev.dnum == d.topology.astral_level.dnum {
            // C In_endgame
            d.depth(d.topology.sanctum_level) + self.hero_level() as i32 / 2
        } else if self.hero_has_amulet() {
            d.deepest_lev_reached(false)
        } else if d.builds_up(lev) {
            d.depth(lev) + 2 * i32::from(d.def(lev).entry_lev - lev.dlevel + 1)
        } else {
            d.depth(lev)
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

    /// [`Self::level_difficulty`] of the level the hero is on.
    // C: dungeon.c level_difficulty
    pub(crate) fn hero_level_difficulty(&self) -> i32 {
        self.level_difficulty(self.current_branch, self.depth)
    }
}

#[cfg(all(test, feature = "oracle"))]
#[path = "difficulty_tests.rs"]
mod tests;

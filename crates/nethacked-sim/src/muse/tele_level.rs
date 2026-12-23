//! The level a cursed or confused scroll of teleportation sends a monster to
//! (C teleport.c `random_teleport_level`, dungeon.c `get_level`).

use nethacked_types::BranchId;

use crate::dungeon::{branch_level, d_level};
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The depths of the shallowest and the deepest level of branch `b`: C's `depth_start` and
    /// `depth_start + dunlevs_in_dungeon - 1`.
    pub(crate) fn depth_range(&self, b: BranchId) -> (i32, i32) {
        let dgn = &self.dungeon.dungeons[b as usize];
        let start = dgn.depth_start;
        (start, start + i32::from(dgn.num_dunlevs) - 1)
    }

    /// C `depth(&u.uz)`: how deep the hero's level lies.
    pub(crate) fn cur_depth(&self) -> i32 {
        self.depth(self.u_uz())
    }

    /// C `Is_botlevel(&u.uz)`: the hero's level is the deepest of its
    /// branch.
    // C: dungeon.c Is_botlevel
    pub(crate) fn is_botlevel(&self) -> bool {
        self.dungeon.is_botlevel(self.u_uz())
    }

    /// C `random_teleport_level()`: the depth a random level teleport goes
    /// to, the current one for none.
    // C: teleport.c random_teleport_level
    pub(crate) fn random_teleport_level(&mut self) -> i32 {
        let cur_depth = self.cur_depth();
        let b = self.current_branch;
        // [the endgame case can only occur in wizard mode]
        let uz = self.u_uz();
        if self.rn2(5) == 0 || self.single_level_branch(uz) || self.in_endgame() {
            return cur_depth;
        }
        let (start, _) = self.depth_range(b);
        let min_depth = if self.In_quest(uz) { start } else { 1 };
        let max_depth = self.depth(d_level((b, self.dng_bottom(b))));
        // Get a random value relative to the current dungeon
        // Range is 1 to current+3, current not counting
        let mut nlev = self.rn2((cur_depth + 3 - min_depth) as u32) as i32 + min_depth;
        if nlev >= cur_depth {
            nlev += 1;
        }
        if nlev > max_depth {
            nlev = max_depth;
            // teleport up if already on bottom
            if self.is_botlevel() {
                nlev -= self.rnd(3) as i32;
            }
        }
        if nlev < min_depth {
            nlev = min_depth;
            if nlev == cur_depth {
                nlev += self.rnd(3) as i32;
                nlev = nlev.min(max_depth);
            }
        }
        nlev
    }

    /// C `get_level(&newlevel, levnum)`: the level of depth `levnum` in the
    /// hero's dungeon, or in the one above it for a depth above its first.
    // C: dungeon.c get_level
    pub(crate) fn get_level(&self, levnum: i32) -> (BranchId, usize) {
        branch_level(self.dungeon.get_level(self.u_uz(), levnum))
    }
}

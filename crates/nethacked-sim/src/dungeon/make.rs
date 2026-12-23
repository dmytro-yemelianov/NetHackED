//! C `dungeon.c`: the making of the dungeon and the moves between its levels. D1's.

use nethacked_arena::DLevel;

use super::Branch;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    // C: dungeon.c init_dungeons
    pub fn init_dungeons(&mut self) {
        self.entered_stub("init_dungeons");
    }

    /// `extract_first`: the list already holds the branch of this `id`.
    // C: dungeon.c insert_branch
    pub fn insert_branch(&mut self, _new_branch: Branch, _extract_first: bool) {
        self.entered_stub("insert_branch");
    }

    // C: dungeon.c assign_level
    pub fn assign_level(&self, _dest: &mut DLevel, _src: DLevel) {
        self.entered_stub("assign_level");
    }

    // C: dungeon.c assign_rnd_level
    pub fn assign_rnd_level(&mut self, _dest: &mut DLevel, _src: DLevel, _range: i32) {
        self.entered_stub("assign_rnd_level");
    }

    // C: dungeon.c find_hell
    pub fn find_hell(&self, _lev: &mut DLevel) {
        self.entered_stub("find_hell");
    }

    // C: dungeon.c goto_hell
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn goto_hell(&mut self, _at_stairs: bool, _falling: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("goto_hell");
    }

    /// An alignment mask; 0 is `AM_NONE`.
    // C: dungeon.c induced_align
    pub fn induced_align(&mut self, _pct: i32) -> u32 {
        self.entered_stub("induced_align");
        0
    }
}

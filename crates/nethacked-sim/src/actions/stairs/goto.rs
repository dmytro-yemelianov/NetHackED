//! The hero changes level (C do.c `goto_level`).

use nethacked_types::BranchId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `goto_level(newlevel, at_stairs, ...)` (do.c:1479), as the stairs
    /// use it: the level is stored, `branch`, `depth` is entered, and the
    /// hero comes to its up stairs (`up_stairs`) or to its down stairs.
    // C: do.c goto_level
    pub(crate) fn goto_level(
        &mut self,
        branch: BranchId,
        depth: usize,
        up_stairs: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let from_depth = self.depth;
        self.pack_current_level();
        (self.current_branch, self.depth) = (branch, depth);
        events.extend(self.unpack_or_generate_level(branch, depth));
        let at = if up_stairs {
            self.level.stairs_up
        } else {
            self.level.stairs_down
        };
        self.arrive_at(at, events);
        events.push(GameEvent::LevelChanged {
            from_depth,
            to_depth: self.depth,
        });
    }
}

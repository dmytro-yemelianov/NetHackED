//! The hero changes level (C do.c `goto_level`).

use nethacked_types::BranchId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `goto_level(newlevel, at_stairs, ...)` (do.c:1479), as the stairs
    /// use it: her companions leave the map with her, the level is stored
    /// with the turn each of its monsters saw last, `branch`, `depth` is
    /// entered at its up stairs (`up_stairs`) or its down stairs, the
    /// companions and the migrants arrive, and then the timers run.
    // C: do.c goto_level
    pub(crate) fn goto_level(
        &mut self,
        branch: BranchId,
        depth: usize,
        up_stairs: bool,
        events: &mut Vec<GameEvent>,
    ) {
        self.stairway_free_all();
        self.mklev(events);
        self.u_on_upstairs();
        self.u_on_dnstairs();
        self.u_on_sstairs(0);
        self.impact_drop(None, self.hero_coord(), 0, events);
        let _ = self.check_special_room(true, self.hero_coord(), self.hero_coord());
        self.fix_shop_damage(events);
        let from_depth = self.depth;
        let mydogs = self.keepdogs(false, events);
        self.update_mlstmv();
        self.pack_current_level();
        (self.current_branch, self.depth) = (branch, depth);
        events.extend(self.unpack_level(branch, depth));
        let at = if up_stairs {
            self.level.stairs_up
        } else {
            self.level.stairs_down
        };
        self.u_on_arrival(at);
        self.losedogs(mydogs, events);
        events.extend(self.level_settled());
        self.collide_on_arrival(events);
        events.push(GameEvent::LevelChanged {
            from_depth,
            to_depth: self.depth,
        });
    }
}

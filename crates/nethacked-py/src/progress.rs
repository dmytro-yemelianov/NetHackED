//! What an episode has seen and how deep it went, for the reward.

use nethacked_sim::SimulationWorld;
use nethacked_types::{BranchId, Coord};

/// A level: the branch and the number in it.
type LevelId = (BranchId, usize);

/// Paid only for a level deeper than any before (C `deepest_lev_reached`),
/// so no stairs can be climbed for it twice.
pub(crate) fn descent_reward(prev_deepest: i32, world: &SimulationWorld) -> f64 {
    50.0 * f64::from((world.deepest_level() - prev_deepest).max(0))
}

/// Tracks tiles seen this episode, keyed by `(level, Coord)`. Nothing is
/// forgotten on a depth change (so stair-dancing cannot farm reward); only
/// `clear` (episode reset) empties it. `len` is the total across all depths.
#[derive(Default)]
pub(crate) struct ExplorationTracker {
    tiles: std::collections::HashSet<(LevelId, Coord)>,
}

impl ExplorationTracker {
    /// Record what the hero sees now; returns how many tiles are new.
    pub(crate) fn record(&mut self, world: &SimulationWorld) -> usize {
        let (visible, _) = world.compute_perception();
        self.observe((world.current_branch, world.depth), visible)
    }

    /// Record visible tiles of `level`; returns how many were newly explored.
    fn observe(&mut self, level: LevelId, visible: impl IntoIterator<Item = Coord>) -> usize {
        let before = self.tiles.len();
        self.tiles.extend(visible.into_iter().map(|c| (level, c)));
        self.tiles.len() - before
    }

    pub(crate) fn clear(&mut self) {
        self.tiles.clear();
    }

    /// Total distinct tiles explored across all depths this episode.
    pub(crate) fn len(&self) -> usize {
        self.tiles.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_agent::AgentSession;
    use nethacked_core::ast::ActionAst;

    const DOOM_1: LevelId = (BranchId::DungeonsOfDoom, 1);
    const DOOM_2: LevelId = (BranchId::DungeonsOfDoom, 2);

    /// A dev game on the first level of the Mines.
    fn in_the_mines() -> AgentSession {
        let mut s = AgentSession::new(1).expect("session");
        s.set_dev(true);
        s.stage(r#"{"goto": "Gnomish Mines"}"#).expect("the Mines");
        s
    }

    #[test]
    fn the_mines_stairs_up_pay_nothing() {
        let mut s = in_the_mines();
        let up = s.world().level.stairs.iter().find(|st| st.up);
        let up = up.and_then(|st| Coord::new(st.sx as usize, st.sy as usize));
        let up = up.expect("stairs up");
        let hero = s.world().player_id;
        s.world_mut().arena.actors[hero].coord = up;
        let deepest = s.world().deepest_level();
        s.step(ActionAst::Ascend).expect("ascend");
        assert_eq!(s.world().current_branch, BranchId::DungeonsOfDoom);
        // the number in the branch rose from 1: it must not pay
        assert!(s.world().depth > 1);
        assert_eq!(descent_reward(deepest, s.world()), 0.0);
    }

    #[test]
    fn a_square_of_mines_1_is_new_after_dlvl_1() {
        let mut t = ExplorationTracker::default();
        let world = in_the_mines();
        let seen = world.world().compute_perception().0;
        let seen: Vec<Coord> = seen.into_iter().collect();
        assert_eq!(t.observe(DOOM_1, seen.clone()), seen.len());
        assert_eq!(t.record(world.world()), seen.len());
    }

    fn c(x: i32, y: i32) -> Coord {
        Coord::new_unchecked(x as _, y as _)
    }

    #[test]
    fn exploration_is_keyed_by_depth_and_never_farmed() {
        let mut t = ExplorationTracker::default();
        assert_eq!(t.observe(DOOM_1, [c(1, 1), c(2, 2)]), 2);
        assert_eq!(t.observe(DOOM_1, [c(1, 1), c(3, 3)]), 1);
        assert_eq!(t.len(), 3);
        // Same coordinates on a new level count as newly explored.
        assert_eq!(t.observe(DOOM_2, [c(1, 1), c(2, 2)]), 2);
        assert_eq!(t.len(), 5);
        // Stair-dancing back to a visited level does not re-reward.
        assert_eq!(t.observe(DOOM_1, [c(1, 1), c(2, 2), c(3, 3)]), 0);
        assert_eq!(t.observe(DOOM_2, [c(1, 1)]), 0);
        assert_eq!(t.len(), 5);
        // Only an explicit clear (episode reset) forgets everything.
        t.clear();
        assert_eq!(t.len(), 0);
        assert_eq!(t.observe(DOOM_1, [c(1, 1)]), 1);
    }
}

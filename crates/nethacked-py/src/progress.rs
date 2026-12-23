//! What an episode has seen, for the reward.

/// Tracks tiles seen this episode, keyed by `(depth, Coord)`. Nothing is
/// forgotten on a depth change (so stair-dancing cannot farm reward); only
/// `clear` (episode reset) empties it. `len` is the total across all depths.
#[derive(Default)]
pub(crate) struct ExplorationTracker {
    tiles: std::collections::HashSet<(u32, nethacked_types::Coord)>,
}

impl ExplorationTracker {
    /// Record visible tiles at `depth`; returns how many were newly explored.
    pub(crate) fn observe(
        &mut self,
        depth: u32,
        visible: impl IntoIterator<Item = nethacked_types::Coord>,
    ) -> usize {
        let before = self.tiles.len();
        self.tiles.extend(visible.into_iter().map(|c| (depth, c)));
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
    use nethacked_types::Coord;

    fn c(x: i32, y: i32) -> Coord {
        Coord::new_unchecked(x as _, y as _)
    }

    #[test]
    fn exploration_is_keyed_by_depth_and_never_farmed() {
        let mut t = ExplorationTracker::default();
        assert_eq!(t.observe(1, [c(1, 1), c(2, 2)]), 2);
        assert_eq!(t.observe(1, [c(1, 1), c(3, 3)]), 1);
        assert_eq!(t.len(), 3);
        // Same coordinates on a new level count as newly explored.
        assert_eq!(t.observe(2, [c(1, 1), c(2, 2)]), 2);
        assert_eq!(t.len(), 5);
        // Stair-dancing back to a visited level does not re-reward.
        assert_eq!(t.observe(1, [c(1, 1), c(2, 2), c(3, 3)]), 0);
        assert_eq!(t.observe(2, [c(1, 1)]), 0);
        assert_eq!(t.len(), 5);
        // Only an explicit clear (episode reset) forgets everything.
        t.clear();
        assert_eq!(t.len(), 0);
        assert_eq!(t.observe(1, [c(1, 1)]), 1);
    }
}

//! The neighbours of a square without a `Vec` (the path searches' inner loop).

use crate::{Coord, Direction};

impl Coord {
    /// Yields what [`Self::neighbors`] collects, in the same compass order.
    pub fn neighbor_iter(self) -> impl Iterator<Item = Coord> {
        Direction::all_compass()
            .into_iter()
            .filter_map(move |d| self.step(d))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Coord, COLNO, ROWNO};

    #[test]
    fn neighbor_iter_matches_neighbors_in_order() {
        let corner = Coord::new_unchecked(0, 0);
        let far_corner = Coord::new_unchecked(COLNO - 1, ROWNO - 1);
        let edge = Coord::new_unchecked(0, ROWNO / 2);
        let middle = Coord::new_unchecked(COLNO / 2, ROWNO / 2);
        for c in [corner, far_corner, edge, middle] {
            assert_eq!(c.neighbor_iter().collect::<Vec<_>>(), c.neighbors());
        }
        assert_eq!(middle.neighbor_iter().count(), 8);
    }
}

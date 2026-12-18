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
    fn neighbor_iter_is_the_compass_order_and_stops_at_the_edge() {
        // the order of `Direction::all_compass()`: N E S W NE SE SW NW
        let middle = Coord::new_unchecked(10, 10);
        let squares = [
            (10, 9),
            (11, 10),
            (10, 11),
            (9, 10),
            (11, 9),
            (11, 11),
            (9, 11),
            (9, 9),
        ];
        let written: Vec<Coord> = squares
            .iter()
            .map(|&(x, y)| Coord::new_unchecked(x, y))
            .collect();
        assert_eq!(middle.neighbor_iter().collect::<Vec<_>>(), written);
        // a corner has three squares: E, S, SE
        let corner = Coord::new_unchecked(0, 0);
        let three = [(1, 0), (0, 1), (1, 1)].map(|(x, y)| Coord::new_unchecked(x, y));
        assert_eq!(corner.neighbor_iter().collect::<Vec<_>>(), three);
        // the far corner has N, W, NW
        let far = Coord::new_unchecked(COLNO - 1, ROWNO - 1);
        let three = [
            (COLNO - 1, ROWNO - 2),
            (COLNO - 2, ROWNO - 1),
            (COLNO - 2, ROWNO - 2),
        ]
        .map(|(x, y)| Coord::new_unchecked(x, y));
        assert_eq!(far.neighbor_iter().collect::<Vec<_>>(), three);
    }
}

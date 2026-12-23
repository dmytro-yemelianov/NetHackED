//! Card M2: caves, the Rogue level, drawbridges and worn engravings, replayed against C's
//! traces and on levels of their own.

use nethacked_sim::world::SimulationWorld;
use nethacked_types::{Coord, Tile};

/// An empty level of the row `row`, from {10, 5} on: `.` floor, `{` a fountain, `|` a wall.
fn level_of(row: &str) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(5);
    w.clear_level_structures();
    for (i, c) in row.chars().enumerate() {
        let tile = match c {
            '.' => Tile::Room,
            '{' => Tile::Fountain {
                looted: false,
                warned: false,
                blessed: false,
            },
            _ => Tile::VWALL,
        };
        w.level.set_tile(Coord::new_unchecked(10 + i, 5), tile);
    }
    w
}

/// C walks back over every square of a room, but fills those of one type from there: a
/// fountain in the way ends the row, and the bounds are of the walk and not of the squares.
// C: mkmap.c flood_fill_rm
#[test]
fn a_flood_of_an_irregular_room_gives_the_bounds_of_c() {
    for (row, start, filled, numbered) in [
        ("|.......|", 14, 7, "ddddddddd"),
        // the walk back ends left of the fountain, and the flood stops at it
        ("|....{..|", 17, 4, "ddddd    "),
        // the leftmost square is the fountain: nothing is filled
        ("|{......|", 17, 0, "         "),
    ] {
        let mut w = level_of(row);
        let found = w.flood_fill_rm(start, 5, 3, true, true);
        let right = if filled == 7 { 17 } else { start };
        assert_eq!(found.bounds(), (11, 5, right, 5), "{row}");
        assert_eq!(found.n_loc_filled, filled, "{row}");
        let numbers: String = (10..19)
            .map(|x| w.level.sq(Coord::new_unchecked(x, 5)))
            .map(|sq| if sq.roomno == 3 { 'd' } else { ' ' })
            .collect();
        assert_eq!(numbers, numbered, "{row}");
        let wall = w.level.sq(Coord::new_unchecked(10, 5));
        assert_eq!(wall.edge, filled > 0, "{row}");
    }
}

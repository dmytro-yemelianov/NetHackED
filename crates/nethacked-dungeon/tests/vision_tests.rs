//! Card S1: C's view over a grid of clear squares (vision.c). The views of
//! whole levels are compared with C's in `nethacked-sim` `sight_tests.rs`.

use nethacked_dungeon::{circle_squares, clear_path, view_from, ClearGrid, Squares};
use nethacked_types::{Coord, COLNO, ROWNO};

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// A grid of the squares `clear` says are clear.
fn grid(clear: impl Fn(usize, usize) -> bool) -> ClearGrid {
    let all = (1..COLNO).flat_map(|x| (0..ROWNO).map(move |y| (x, y)));
    let clear = all.filter(|(x, y)| clear(*x, *y)).map(|(x, y)| at(x, y));
    ClearGrid::new(clear.collect())
}

fn seen(grid: &ClearGrid, from: Coord, range: usize) -> Squares {
    let mut seen = Squares::default();
    view_from(grid, from, range, &mut |c| seen.insert(c));
    seen
}

#[test]
fn inside_stone_the_next_squares_are_seen() {
    let stone = grid(|_, _| false);
    let seen = seen(&stone, at(10, 10), 0);
    assert!(seen.contains(at(10, 10)));
    assert_eq!(seen.len(), 9);
}

#[test]
fn an_open_room_is_seen_to_its_walls() {
    let inner = |x: usize, y: usize| (6..=11).contains(&x) && (6..=9).contains(&y);
    let room = grid(inner);
    for from in [at(6, 6), at(8, 7), at(11, 9)] {
        let seen = seen(&room, from, 0);
        assert_eq!(seen.len(), 8 * 6, "{from:?}");
        assert!(seen.contains(at(5, 5)) && seen.contains(at(12, 10)));
    }
}

/// In an empty hall both answer yes for every pair of squares. Past pillars
/// they may differ, as in C: the line of `clear_path` is one of many.
#[test]
fn a_clear_path_is_straight_and_one_way() {
    let hall = |x: usize, y: usize| (12..=30).contains(&x) && (5..=15).contains(&y);
    let squares: Vec<Coord> = (12..=30)
        .flat_map(|x| (5..=15).map(move |y| at(x, y)))
        .collect();
    let empty = grid(hall);
    for &from in &squares {
        let seen = seen(&empty, from, 0);
        let path = |to| clear_path(|c| empty.is_clear(c), from, to);
        assert!(squares.iter().all(|to| seen.contains(*to) && path(*to)));
    }
    // a pillar between two squares of a row, a column and a diagonal
    for (a, b) in [
        ((14, 10), (26, 10)),
        ((20, 6), (20, 14)),
        ((16, 6), (24, 14)),
    ] {
        let pillar = grid(|x, y| hall(x, y) && (x, y) != (20, 10));
        let (a, b) = (at(a.0, a.1), at(b.0, b.1));
        for (from, to) in [(a, b), (b, a)] {
            assert!(!clear_path(|c| pillar.is_clear(c), from, to));
            assert!(!seen(&pillar, from, 0).contains(to));
            // the ends do not count
            assert!(clear_path(|c| pillar.is_clear(c), from, at(20, 10)));
            assert!(seen(&pillar, from, 0).contains(at(20, 10)));
        }
    }
}

#[test]
fn a_range_cuts_the_view_to_a_circle() {
    let open = grid(|_, _| true);
    for (range, size) in [(1, 9), (2, 21), (3, 37)] {
        let circle: Squares = circle_squares(at(40, 10), range).collect();
        assert_eq!(circle.len(), size, "{range}");
        assert_eq!(seen(&open, at(40, 10), range), circle, "{range}");
    }
    // the map's edge cuts it too; C's column 0 is a square of stone
    assert_eq!(seen(&open, at(1, 0), 1).len(), 6);
    assert_eq!(seen(&open, at(COLNO - 1, ROWNO - 1), 1).len(), 4);
}

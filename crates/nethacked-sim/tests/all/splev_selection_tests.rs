//! Card E1: the selections of the level files. Many of the files here say what C's own
//! `test/test_sel.lua` says; the other expected squares are worked out from selvar.c by hand.

use nethacked_dungeon::room::{Rect, Room, RoomType, ROOMOFFSET};
use nethacked_sim::splev::selection::{SelGradient, Selection, W_ANY, W_EAST, W_NORTH, W_WEST};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, Tile, COLNO, ROWNO};

fn world() -> SimulationWorld {
    SimulationWorld::new_with_seed(5)
}

/// Runs `text` as a level file; its map begins at column 1.
fn load(world: &mut SimulationWorld, text: &str) -> Result<(), String> {
    let loaded = world.load_level_text("t.lua", Some(text), &mut Vec::new());
    loaded.map_err(|e| e.to_string())
}

/// Each line is a Lua truth; `empty` is a new selection.
fn holds(lines: &[&str]) {
    for line in lines {
        let text = format!("local empty = selection.new()\n{line}");
        assert_eq!(load(&mut world(), &text), Ok(()), "{line}");
    }
}

/// The squares of a selection, row by row.
fn squares(sel: &Selection) -> Vec<(i32, i32)> {
    let all = (0..ROWNO as i32).flat_map(|y| (0..COLNO as i32).map(move |x| (x, y)));
    all.filter(|&(x, y)| sel.selection_getpoint(x, y) != 0)
        .collect()
}

fn of(points: &[(i32, i32)]) -> Selection {
    let mut sel = Selection::selection_new();
    for &(x, y) in points {
        sel.selection_setpoint(x, y, 1);
    }
    sel
}

fn bounds(sel: &mut Selection) -> (i16, i16, i16, i16) {
    let mut b = Default::default();
    sel.selection_getbounds(&mut b);
    (b.lx, b.ly, b.hx, b.hy)
}

#[test]
fn the_bounds_follow_the_squares_as_c_keeps_them() {
    let mut sel = Selection::selection_new();
    assert_eq!(bounds(&mut sel), (0, 0, 79, 20), "without squares");
    sel.selection_setpoint(5, 4, 1);
    sel.selection_setpoint(9, 2, 1);
    sel.selection_setpoint(80, 2, 1);
    assert_eq!(bounds(&mut sel), (5, 2, 9, 4));
    // a 0 at any square makes them dirty, and a square set after it does not widen them
    sel.selection_setpoint(30, 10, 0);
    assert!(sel.bounds_dirty);
    sel.selection_setpoint(20, 10, 1);
    assert_eq!((sel.bounds.hx, sel.bounds.hy), (9, 4));
    assert_eq!(bounds(&mut sel), (5, 2, 20, 10));
    sel.selection_clear(1);
    assert_eq!(squares(&sel).len(), COLNO * ROWNO);
    sel.selection_not();
    assert_eq!(squares(&sel), []);
}

#[test]
fn a_line_is_bresenhams() {
    let mut sel = Selection::selection_new();
    sel.selection_do_line((1, 1), (6, 3));
    let line = [(1, 1), (2, 1), (3, 2), (4, 2), (5, 3), (6, 3)];
    assert_eq!(squares(&sel), line);
    let mut back = Selection::selection_new();
    back.selection_do_line((4, 7), (3, 4));
    // d0 is 2*1-3 = -1, 1, -3 and -1: one step aside, at the second square down
    assert_eq!(squares(&back), [(3, 4), (3, 5), (4, 6), (4, 7)]);
}

#[test]
fn an_ellipse_is_drawn_or_filled() {
    let mut circle = Selection::selection_new();
    circle.selection_do_ellipse((10, 10), (2, 2), true);
    let mut ring = Vec::new();
    ring.extend([(9, 8), (10, 8), (11, 8), (8, 9), (12, 9), (8, 10), (12, 10)]);
    ring.extend([(8, 11), (12, 11), (9, 12), (10, 12), (11, 12)]);
    assert_eq!(squares(&circle), ring);
    let mut disc = Selection::selection_new();
    disc.selection_do_ellipse((10, 10), (2, 2), false);
    let inside = (9..12).flat_map(|y| (9..12).map(move |x| (x, y)));
    let mut all: Vec<_> = ring.into_iter().chain(inside).collect();
    all.sort_by_key(|&(x, y)| (y, x));
    assert_eq!(squares(&disc), all);
}

#[test]
fn a_gradient_takes_the_near_and_draws_for_the_far() {
    let mut w = world();
    let mut undrawn = w.clone();
    let line = ((10, 10), (14, 10));
    let mut round = Selection::selection_new();
    round.selection_do_gradient(&mut w, line.0, line.1, SelGradient::Radial, (2, 2));
    // five rows of the line's columns, then three and one beyond each end
    assert_eq!(squares(&round).len(), 25 + 2 * (3 + 1));
    let mut square = Selection::selection_new();
    square.selection_do_gradient(&mut w, line.0, line.1, SelGradient::Square, (2, 2));
    assert_eq!(squares(&square).len(), 9 * 5);
    assert_eq!(bounds(&mut square), (8, 8, 16, 12));

    // column by column, a draw for each square further than mindist and up to maxdist
    let mut sel = Selection::selection_new();
    sel.selection_do_gradient(&mut w, (40, 10), (40, 10), SelGradient::Radial, (3, 1));
    let mut expected = Vec::new();
    for (x, y) in (37..=43).flat_map(|x| (7..=13).map(move |y| (x, y))) {
        let d = (x - 40) * (x - 40) + (y - 10) * (y - 10);
        if d <= 1 || (d <= 9 && d - 1 < undrawn.rn2(8) as i32) {
            expected.push((x, y));
        }
    }
    expected.sort_by_key(|&(x, y)| (y, x));
    assert_eq!(squares(&sel), expected);
    assert_eq!(w.rn2(1_000_000), undrawn.rn2(1_000_000));
}

#[test]
fn a_random_line_moves_its_middles() {
    let mut w = world();
    let mut c = w.clone();
    let mut sel = Selection::selection_new();
    sel.selection_do_randline(&mut w, (10, 10), (20, 10), 5, 2);
    // roughness 5, then 10 / 3 for each half: x first, moved by the draw less half of it
    let mut near = |x: i32, y: i32, rough: i32| {
        let dx = c.rn2(rough as u32) as i32 - rough / 2;
        (x + dx, y + c.rn2(rough as u32) as i32 - rough / 2)
    };
    let mid = near(15, 10, 5);
    let left = near((10 + mid.0) / 2, (10 + mid.1) / 2, 3);
    let right = near((mid.0 + 20) / 2, (mid.1 + 10) / 2, 3);
    assert_eq!(squares(&sel), squares(&of(&[mid, left, right, (20, 10)])));
    assert_eq!(w.rn2(1_000_000), c.rn2(1_000_000));
    // where C would draw for ever
    let mut far = Selection::selection_new();
    far.selection_do_randline(&mut w, (200, 10), (240, 10), 5, 3);
    assert_eq!(squares(&far), []);
}

#[test]
fn a_selection_grows_to_a_diagonal_by_both_its_directions() {
    for (dir, expected) in [
        (W_NORTH, vec![(5, 4), (5, 5)]),
        (W_NORTH | W_WEST, vec![(4, 4), (5, 4), (4, 5), (5, 5)]),
        (W_EAST | W_WEST, vec![(4, 5), (5, 5), (6, 5)]),
    ] {
        let mut sel = of(&[(5, 5)]);
        sel.selection_do_grow(dir);
        assert_eq!(squares(&sel), expected);
    }
    let mut corner = of(&[(0, 0), (79, 20)]);
    corner.selection_do_grow(W_ANY);
    assert_eq!(squares(&corner).len(), 8);
}

#[test]
fn a_floodfill_goes_where_its_test_lets_it() {
    let mut w = world();
    let mut sel = Selection::selection_new();
    sel.selection_floodfill(&w, 5, 5, true);
    assert_eq!(squares(&sel), [], "no test is set");
    // two bars that touch at a corner
    w.set_selection_floodfillchk(|_, x, y| {
        (y == 5 && (5..8).contains(&x)) || (y == 6 && (8..10).contains(&x))
    });
    sel.selection_floodfill(&w, 6, 5, false);
    assert_eq!(squares(&sel), [(5, 5), (6, 5), (7, 5)]);
    sel.selection_floodfill(&w, 6, 5, true);
    assert_eq!(squares(&sel).len(), 5);
    // the first square is not tested
    let mut alone = Selection::selection_new();
    alone.selection_floodfill(&w, 40, 15, true);
    assert_eq!(squares(&alone), [(40, 15)]);
}

#[test]
fn a_choice_by_chance_goes_column_by_column() {
    let mut w = world();
    let mut c = w.clone();
    let mut sel = of(&[(7, 3), (5, 9), (5, 2), (6, 6)]);
    let columns = [(5, 2), (5, 9), (6, 6), (7, 3)];
    let kept = sel.selection_filter_percent(&mut w, 50);
    let mut expected = columns.to_vec();
    expected.retain(|_| c.rn2(100) < 50);
    assert_eq!(squares(&kept), squares(&of(&expected)));

    let mut left = columns.to_vec();
    while !left.is_empty() {
        let (x, y) = left.remove(c.rn2(left.len() as u32) as usize);
        let at = Coord::new_unchecked(x as usize, y as usize);
        assert_eq!(sel.selection_rndcoord(&mut w, true), Some(at));
    }
    assert_eq!(sel.selection_rndcoord(&mut w, true), None);
    assert_eq!(w.rn2(1_000_000), c.rn2(1_000_000));
}

#[test]
fn a_walk_goes_by_columns_in_the_engine_and_by_rows_in_a_file() {
    let mut walked = Vec::new();
    of(&[(0, 1), (7, 3), (5, 9), (5, 2)]).selection_iterate(&mut |x, y| walked.push((x, y)));
    assert_eq!(
        walked,
        [(5, 2), (5, 9), (7, 3)],
        "column 0 is not of the map"
    );
    holds(&[
        "local s, t = empty:rect(3,2, 4,3), '' \
         s:iterate(function(x, y) t = t .. x .. y .. ' ' end) assert(t == '32 42 33 43 ', t)",
        // a square taken out on the way is not visited
        "local s, n = empty:line(3,2, 6,2), 0 \
         s:iterate(function(x, y) n = n + 1; s:set(x + 1, y, 0) end) assert(n == 2)",
    ]);
}

#[test]
fn the_functions_of_c_s_own_test_file() {
    holds(&[
        "assert(empty:get(1,2) == 0); empty:set(1,2); assert(empty:get({1,2}) == 1)",
        "local p = empty:set(1,2):rndcoord(1) assert(p.x == 1 and p.y == 2 and empty:numpoints() == 0)",
        "local p = empty:rndcoord(1) assert(p.x == -1 and p.y == -1)",
        "local a = selection.negate() assert(a:numpoints() == 80 * 21 and a:negate():get(4,4) == 0)",
        "local a, b = selection.set(5,5):set(6,5), selection.set(5,5):set(5,6) \
         assert((a & b):numpoints() == 1 and (a | b):numpoints() == 3 and (a + b):numpoints() == 3) \
         assert((a ~ b):numpoints() == 2 and (a - b):numpoints() == 1 and (a - b):get(6,5) == 1) \
         assert(a:numpoints() == 2 and b:numpoints() == 2)",
        "local a = selection.negate() assert(a:percentage(100):numpoints() == 1680) \
         assert(a:percentage(0):numpoints() == 0)",
        "local b = empty:line(1,1, 5,5) assert(b:numpoints() == 5 and b:get(4,4) == 1) \
         assert(b:line(10,1, 10,5):numpoints() == 10 and empty:numpoints() == 0)",
        "local b = empty:rect(1,1, 3,3) assert(b:numpoints() == 8 and b:get(2,2) == 0)",
        "assert(empty:fillrect(1,1, 3,3):numpoints() == 9)",
        "assert(selection.area(4,1, 4,3):numpoints() == 3)",
        "local b = empty:randline(1,1, 5,5, 0) assert(b:numpoints() == 5 and b:get(3,3) == 1)",
        "empty:set(5,5) assert(empty:grow():numpoints() == 9 and empty:numpoints() == 1) \
         local c = empty:grow('north') assert(c:numpoints() == 2 and c:get(5,4) == 1) \
         assert(c:grow('east'):numpoints() == 4)",
        "local r = empty:set(5,5):set(7,5):set(5,6):bounds() \
         assert(r.lx == 6 and r.ly == 5 and r.hx == 8 and r.hy == 6)",
        "local a = selection.fillrect(1,1, 3,3) assert(a:describe_size() == 'square 3 by 3') \
         a:set(1,1, 0) assert(a:describe_size() == 'irregularly shaped 3 by 3')",
        "assert(selection.fillrect(1,1, 4,3):describe_size() == 'rectangular 4 by 3')",
        "local g = selection.gradient({ x = 9, y = 9, x2 = 12, y2 = 9, mindist = 2, maxdist = 2 }) \
         assert(g:numpoints() == 20 + 8)",
    ]);
}

#[test]
fn a_shape_is_new_or_drawn_on_the_selection_given() {
    holds(&[
        // circle and ellipse change it, the lines give another
        "empty:circle(40,10, 2) assert(empty:numpoints() == 12)",
        "local s = empty:ellipse(40,10, 2,2, 1) assert(s == empty and s:numpoints() == 21)",
        "assert(selection.circle(40,10, 2, 1):numpoints() == 21 and empty:numpoints() == 0)",
        "assert(selection.ellipse(40,10, 2,2):numpoints() == 12)",
        "local c = empty:clone(); c:set(3,3) assert(empty:numpoints() == 0)",
        "assert(getmetatable(empty).__index == nil and type(getmetatable(empty).__gc) == 'function')",
    ]);
}

/// `&` leaves its result with dirty bounds, which `|` takes as they are.
#[test]
fn an_operator_reads_the_bounds_that_are_there() {
    let both = "local a = empty:fillrect(3,3, 9,9) & empty:fillrect(5,5, 20,9)";
    holds(&[
        &format!(
            "{both} assert(a:numpoints() == 25 and (a | selection.set(40,2)):numpoints() == 26)"
        ),
        &format!("{both} assert((a | selection.set(40,2)):numpoints() == 1)"),
    ]);
}

#[test]
fn a_room_gives_its_squares_but_for_the_edges() {
    let mut w = world();
    w.level.rooms = vec![Room::new(Rect::new(9, 4, 6, 4), RoomType::Normal)];
    w.level.nroom = 1;
    assert_eq!(squares(&w.selection_from_mkroom(None)), []);
    w.level.sq.clear();
    for (x, y) in (9..=15).flat_map(|x| (4..=8).map(move |y| (x, y))) {
        let sq = w.level.sq.entry(Coord::new_unchecked(x, y)).or_default();
        sq.roomno = ROOMOFFSET;
        sq.edge = x == 9 || x == 15 || y == 4 || y == 8 || (x, y) == (12, 6);
    }
    let mut room = w.selection_from_mkroom(Some(0));
    assert_eq!(squares(&room).len(), 5 * 3 - 1);
    assert_eq!(bounds(&mut room), (10, 5, 14, 7));
    let text = "assert(selection.room(0):numpoints() == 14 and selection.room(1):numpoints() == 0)";
    assert_eq!(load(&mut w, text), Ok(()));
}

#[test]
fn a_mistake_in_a_call_is_an_error_of_the_file() {
    for (text, expected) in [
        (
            "selection.line(1, 2)",
            "selection.line: illegal arguments (line 1 t.lua)",
        ),
        (
            "selection.rect()",
            "selection.rect: illegal arguments (line 1 t.lua)",
        ),
        (
            "selection.area(1)",
            "selection.fillrect: illegal arguments (line 1 t.lua)",
        ),
        ("selection.set()", "Selection setpoint error (line 1 t.lua)"),
        ("selection.circle(1)", "wrong parameters (line 1 t.lua)"),
        ("selection.floodfill(1)", "wrong parameters (line 1 t.lua)"),
        (
            "selection.new():filter_mapchar('?')",
            "Erroneous map char (line 1 t.lua)",
        ),
        (
            "selection.new():get(1)",
            "l_selection_getpoint: Incorrect params (line 1 t.lua)",
        ),
        (
            "selection.gradient(1)",
            "selection.gradient requires table argument (line 1 t.lua)",
        ),
        (
            "selection.numpoints(1)",
            "t.lua:1: bad argument #1 to 'numpoints' (userdata expected, got number)",
        ),
        (
            "selection.numpoints(obj.new('rock'))",
            "t.lua:1: bad argument #1 to 'numpoints' (selection expected, got userdata)",
        ),
        (
            "selection.new():grow('up')",
            "t.lua:1: bad argument #2 to 'grow' (invalid option 'up')",
        ),
        (
            "selection.set(1,1):iterate(function() nh.rn2() end)",
            "Wrong args (line 1 t.lua)",
        ),
    ] {
        let error = load(&mut world(), text).unwrap_err();
        assert_eq!(error, format!("Lua error: {expected}"), "{text}");
    }
}

#[test]
fn a_square_by_chance_is_one_of_the_map() {
    let mut w = world();
    let mut c = w.clone();
    let text = "s = selection.new():set() assert(s:numpoints() == 1) \
                local r = s:bounds() nh.pline(r.lx .. ' ' .. r.ly)";
    let mut events = Vec::new();
    w.level.set_tile(Coord::new_unchecked(1, 1), Tile::Stone);
    w.load_level_text("t.lua", Some(text), &mut events).unwrap();
    // nhlib.lua's shuffle of `align`, then a column and a row
    c.rn2(3);
    c.rn2(2);
    let (x, y) = (1 + c.rn2(COLNO as u32 - 1), c.rn2(ROWNO as u32));
    let told = format!("{events:?}");
    assert!(told.contains(&format!("{x} {y}")), "{told}");
}

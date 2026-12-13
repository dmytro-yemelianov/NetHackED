//! C's geometry of sight (vision.c): which squares have a clear line from a
//! square. It knows a grid of clear squares and nothing else: what blocks a
//! square (walls, closed doors, boulders, mimics), what is lit and what the
//! hero sees belong to the simulation.

use nethacked_types::{Coord, CIRCLE_DATA, CIRCLE_START, COLNO, ROWNO};

/// C vision.h `MAX_RADIUS`: the largest circle of `CIRCLE_DATA`.
const LARGEST_CIRCLE: usize = CIRCLE_START.len() - 1;

const LAST_COL: i32 = COLNO as i32 - 1;

/// A set of squares of the map, one bit each.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Squares {
    rows: [u128; ROWNO],
}

impl Squares {
    pub fn insert(&mut self, c: Coord) {
        self.rows[c.y] |= 1 << c.x;
    }

    pub fn remove(&mut self, c: Coord) {
        self.rows[c.y] &= !(1 << c.x);
    }

    pub fn contains(&self, c: Coord) -> bool {
        c.x < COLNO && c.y < ROWNO && self.rows[c.y] >> c.x & 1 == 1
    }

    pub fn is_empty(&self) -> bool {
        self.rows.iter().all(|r| *r == 0)
    }

    pub fn len(&self) -> usize {
        self.rows.iter().map(|r| r.count_ones() as usize).sum()
    }

    /// Row by row, each from the left.
    pub fn iter(&self) -> impl Iterator<Item = Coord> + '_ {
        self.rows.iter().enumerate().flat_map(|(y, &row)| {
            let mut left = row;
            std::iter::from_fn(move || {
                let x = left.trailing_zeros() as usize;
                (left != 0).then(|| {
                    left &= left - 1;
                    Coord::new_unchecked(x, y)
                })
            })
        })
    }
}

impl FromIterator<Coord> for Squares {
    fn from_iter<I: IntoIterator<Item = Coord>>(iter: I) -> Self {
        let mut set = Self::default();
        iter.into_iter().for_each(|c| set.insert(c));
        set
    }
}

/// C `circle_ptr(range)`: the half width of each row of the circle, from its
/// centre down. The entry after the last begins the next circle, which is
/// larger: [`View::side`] ends a circle by it.
///
/// # Panics
///
/// As C panics: for a range of 0 or above 15 (`MAX_RADIUS`).
// C: vision.h circle_ptr
fn circle(range: usize) -> &'static [i16] {
    assert!(
        (1..=LARGEST_CIRCLE).contains(&range),
        "view_from called with range {range}"
    );
    &CIRCLE_DATA[CIRCLE_START[range] as usize..]
}

/// The squares of C's circle of radius `range` (1 to 15) around `at`, row by
/// row, each from the left. Column 0 is not part of C's map (`isok`).
// C: part of `do_light_sources` (light.c) and `do_clear_area` (vision.c)
pub fn circle_squares(at: Coord, range: usize) -> impl Iterator<Item = Coord> {
    let limits = circle(range);
    let rows = at.y.saturating_sub(range)..=(at.y + range).min(ROWNO - 1);
    rows.flat_map(move |y| {
        let offset = limits[y.abs_diff(at.y)] as usize;
        let cols = at.x.saturating_sub(offset).max(1)..=(at.x + offset).min(COLNO - 1);
        cols.map(move |x| Coord::new_unchecked(x, y))
    })
}

/// C `viz_clear`, `left_ptrs` and `right_ptrs`: which squares light passes,
/// and for each square where its run of clear or blocked squares ends.
#[derive(Debug, Clone)]
pub struct ClearGrid {
    clear: Squares,
    /// For a clear square the first blocked one to its left, or 0; for a
    /// blocked one the leftmost of its run.
    left: [[u8; COLNO]; ROWNO],
    /// The same to the right, or `COLNO - 1`.
    right: [[u8; COLNO]; ROWNO],
}

impl ClearGrid {
    /// The grid of the squares `clear` holds. Column 0 is always stone.
    // C: vision.c vision_reset
    pub fn new(mut clear: Squares) -> Self {
        let mut grid = Self {
            clear,
            left: [[0; COLNO]; ROWNO],
            right: [[0; COLNO]; ROWNO],
        };
        for y in 0..ROWNO {
            clear.remove(Coord::new_unchecked(0, y));
            let is_clear = |x| clear.contains(Coord::new_unchecked(x, y));
            let mut from = 0;
            while from < COLNO {
                let run = (from..COLNO).take_while(|&x| is_clear(x) == is_clear(from));
                let to = from + run.count() - 1;
                let (left, right) = match is_clear(from) {
                    true => (from - 1, (to + 1).min(COLNO - 1)),
                    false => (from, to),
                };
                grid.left[y][from..=to].fill(left as u8);
                grid.right[y][from..=to].fill(right as u8);
                from = to + 1;
            }
        }
        grid.clear = clear;
        grid
    }

    /// Light passes `c`.
    pub fn is_clear(&self, c: Coord) -> bool {
        self.clear.contains(c)
    }

    fn at(&self, row: i32, col: i32) -> bool {
        self.clear.rows[row as usize] >> col & 1 == 1
    }
}

/// C `clear_path(col1, row1, col2, row2)`: whether light passes every square
/// of the straight line (Bresenham's) between the two; the ends do not count.
/// C has a function per quadrant; they differ in the signs of the step only.
// C: vision.c clear_path, _q1_path, _q2_path, _q3_path, _q4_path
pub fn clear_path(is_clear: impl Fn(Coord) -> bool, from: Coord, to: Coord) -> bool {
    line_is_clear(
        |row, col| is_clear(Coord::new_unchecked(col as usize, row as usize)),
        (from.y as i32, from.x as i32),
        (to.y as i32, to.x as i32),
    )
}

/// The line from `(row, col)` to `(row, col)` for [`clear_path`] and [`View`].
fn line_is_clear(clear: impl Fn(i32, i32) -> bool, from: (i32, i32), to: (i32, i32)) -> bool {
    let (mut y, mut x) = from;
    let (dy, dx) = ((to.0 - y).abs(), (to.1 - x).abs());
    let (sy, sx) = ((to.0 - y).signum(), (to.1 - x).signum());
    let (dys, dxs) = (dy << 1, dx << 1);
    let steep = dy > dx;
    let mut err = if steep { dxs - dy } else { dys - dx };
    for _ in 1..dy.max(dx) {
        if steep {
            if err >= 0 {
                x += sx;
                err -= dys;
            }
            y += sy;
            err += dxs;
        } else {
            if err >= 0 {
                y += sy;
                err -= dxs;
            }
            x += sx;
            err += dys;
        }
        if !clear(y, x) {
            return false;
        }
    }
    true
}

/// C `view_from(srow, scol, ..., range, func, arg)`: calls `func` for every
/// square that can be seen from `from`, in C's order: its own row, then the
/// rows below and the rows above, each to the right and to the left. A square
/// straight above or below may come twice. `range` 0 is unlimited, else the
/// view ends at C's circle of that radius (1 to 15).
// C: vision.c view_from
pub fn view_from(grid: &ClearGrid, from: Coord, range: usize, func: &mut dyn FnMut(Coord)) {
    let (row, col) = (from.y as i32, from.x as i32);
    let (mut left, mut right) = own_row(grid, row, col);
    let limits = (range != 0).then(|| {
        let reach = range as i32;
        (left, right) = (left.max(col - reach), right.min(col + reach));
        &circle(range)[1..]
    });
    let mut view = View {
        grid,
        start: (row, col),
        step: 1,
        mirror: 1,
        func,
    };
    view.see(row, left, right);
    for step in [1, -1] {
        let nrow = row + step;
        if !(0..ROWNO as i32).contains(&nrow) {
            continue;
        }
        view.step = step;
        if col < LAST_COL {
            view.mirror = 1;
            view.side(nrow, col, right, limits);
        }
        if col > 0 {
            view.mirror = -1;
            view.side(nrow, -col, -left, limits);
        }
    }
}

/// The extent of sight on the starting row. In stone one sees the squares
/// next to one, or along an open row that begins there.
// C: part of `view_from` (vision.c)
fn own_row(grid: &ClearGrid, row: i32, col: i32) -> (i32, i32) {
    let left = |c: i32| i32::from(grid.left[row as usize][c as usize]);
    let right = |c: i32| i32::from(grid.right[row as usize][c as usize]);
    if grid.at(row, col) {
        return (left(col), right(col));
    }
    let to_left = match col {
        0 => 0,
        _ if grid.at(row, col - 1) => left(col - 1),
        _ => col - 1,
    };
    let to_right = match col {
        LAST_COL => LAST_COL,
        _ if grid.at(row, col + 1) => right(col + 1),
        _ => col + 1,
    };
    (to_left, to_right)
}

/// C's "Algorithm C" for one quadrant. C has `right_side` and, as its mirror
/// image, `left_side`; here the left side is the right one with the columns
/// negated (`mirror` -1), so that a larger column is always farther out.
struct View<'a> {
    grid: &'a ClearGrid,
    /// The row and the (true) column one looks from.
    start: (i32, i32),
    /// Up (-1) or down (1).
    step: i32,
    /// 1 to the right, -1 to the left.
    mirror: i32,
    func: &'a mut dyn FnMut(Coord),
}

impl View<'_> {
    /// Calls the function for the squares between two (mirrored) columns,
    /// from the left of the map.
    fn see(&mut self, row: i32, near: i32, far: i32) {
        let (a, b) = (near * self.mirror, far * self.mirror);
        for col in a.min(b)..=a.max(b) {
            (self.func)(Coord::new_unchecked(col as usize, row as usize));
        }
    }

    fn is_clear(&self, row: i32, col: i32) -> bool {
        self.grid.at(row, col * self.mirror)
    }

    /// C `right_ptrs` or `left_ptrs`.
    fn far_edge(&self, row: i32, col: i32) -> i32 {
        let ptrs = match self.mirror {
            1 => &self.grid.right,
            _ => &self.grid.left,
        };
        i32::from(ptrs[row as usize][(col * self.mirror) as usize]) * self.mirror
    }

    /// C's `q1_path` to `q4_path` from the start.
    fn path(&self, row: i32, col: i32) -> bool {
        let to = (row, col * self.mirror);
        line_is_clear(|r, c| self.grid.at(r, c), self.start, to)
    }

    /// Marks what is visible of `row` and the rows beyond it: `near` and
    /// `mark` are the first and last column seen on the row before, `limits`
    /// the circle from this row on.
    // C: vision.c right_side, left_side
    fn side(&mut self, row: i32, mut near: i32, mut mark: i32, limits: Option<&[i16]>) {
        let nrow = row + self.step;
        // the row after the circle's last begins a new, larger circle
        let deeper =
            (0..ROWNO as i32).contains(&nrow) && limits.is_none_or(|limit| limit[0] >= limit[1]);
        let start_col = self.start.1 * self.mirror;
        let mut lim_max = if self.mirror == 1 { LAST_COL } else { 0 };
        if let Some(limit) = limits {
            lim_max = lim_max.min(start_col + i32::from(limit[0]));
            mark = mark.min(lim_max);
        }
        while near <= mark {
            let edge = self.far_edge(row, near).min(lim_max);
            if !self.is_clear(row, near) {
                let wall = self.far_side_of_wall(row, edge, mark);
                self.see(row, near, wall);
                near = wall + 1;
                continue;
            }
            // no check is needed where the near side is the start column
            if near != start_col {
                while near <= edge && !self.path(row, near) {
                    near += 1;
                }
                if near > lim_max {
                    return;
                }
                if near == lim_max {
                    self.see(row, lim_max, lim_max);
                    return;
                }
                if near >= edge {
                    near = edge; // the far wall of the opening can be seen
                    continue;
                }
            }
            let mut far = self.far_side_of_opening(row, edge, mark);
            if near <= far {
                // a break in a wall next to one: the wall stays in view
                let at_start = near == far && near == start_col;
                let last = if self.mirror == 1 { LAST_COL } else { 0 };
                if at_start && start_col < last && !self.is_clear(row, start_col + 1) {
                    far = start_col + 1;
                }
                far = far.min(lim_max);
                self.see(row, near, far);
                if deeper {
                    self.side(nrow, near, far, limits.map(|limit| &limit[1..]));
                }
                near = far + 1;
            }
        }
    }

    /// How far a wall that begins in view is seen: to its end, or one past
    /// the mark when the mark of the row before was clear (C's "kludge so
    /// corners with an adjacent doorway show up").
    // C: part of `right_side` and `left_side` (vision.c)
    fn far_side_of_wall(&self, row: i32, edge: i32, mark: i32) -> i32 {
        if edge <= mark {
            edge
        } else {
            mark + i32::from(self.is_clear(row - self.step, mark))
        }
    }

    /// How far an opening is seen: to its edge, or round the corner of the
    /// row before as far as the path from the start is clear.
    // C: part of `right_side` and `left_side` (vision.c)
    fn far_side_of_opening(&self, row: i32, edge: i32, mark: i32) -> i32 {
        if mark >= edge {
            return edge;
        }
        let hidden = (mark..=edge).find(|&col| !self.path(row, col));
        hidden.map_or(edge, |col| col - 1)
    }
}

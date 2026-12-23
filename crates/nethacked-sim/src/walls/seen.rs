//! From which sides the hero has seen a square (C `rm.seenv`).

use nethacked_dungeon::{circle_squares, Squares};
use nethacked_types::Coord;

use super::{SV0, SV1, SV2, SV3, SV4, SV5, SV6, SV7, SVALL};
use crate::world::SimulationWorld;

/// C `seenv_matrix[dy + 1][dx + 1]` for one who looks from `from` to `to`:
/// the side she sees. C's `dy` is up.
// C: display.c seenv_matrix, set_seenv
fn side_seen(from: Coord, to: Coord) -> u8 {
    const SEENV_MATRIX: [[u8; 3]; 3] = [[SV2, SV1, SV0], [SV3, SVALL, SV7], [SV4, SV5, SV6]];
    let row = from.y.cmp(&to.y) as i8 + 1;
    let col = to.x.cmp(&from.x) as i8 + 1;
    SEENV_MATRIX[row as usize][col as usize]
}

impl SimulationWorld {
    /// C `set_seenv(lev, x0, y0, x, y)`: `to` has been seen from `from`.
    // C: display.c set_seenv
    pub(crate) fn set_seenv(&mut self, from: Coord, to: Coord) {
        let seenv = self.level.seenv(to) | side_seen(from, to);
        self.level.set_seenv(to, seenv);
    }

    /// C `unset_seenv(lev, x0, y0, x1, y1)`: `to` has not been seen from the
    /// square `from` beside it.
    // C: display.c unset_seenv
    pub(crate) fn unset_seenv(&mut self, from: Coord, to: Coord) {
        let seenv = self.level.seenv(to) & !side_seen(from, to);
        self.level.set_seenv(to, seenv);
    }

    /// The sides of `c`, a square in sight, that the hero sees from where she
    /// is (C `new_angle`): all of them with x-ray vision.
    // C: part of `vision_recalc` (vision.c)
    pub(crate) fn sides_in_view(&self, c: Coord) -> u8 {
        let here = self.hero_coord();
        let xray = usize::try_from(self.plight.xray_range).unwrap_or(0);
        if xray > 0 && circle_squares(here, xray).any(|near| near == c) {
            return SVALL;
        }
        side_seen(here, c)
    }

    /// C `seenv` of `c`, a square in sight, once it is drawn.
    pub(crate) fn sides_with_view(&self, c: Coord) -> u8 {
        self.level.seenv(c) | self.sides_in_view(c)
    }

    /// The hero has seen every square of `cansee` from where she is.
    // C: part of `vision_recalc` (vision.c)
    pub(crate) fn see_sides(&mut self, cansee: &Squares) {
        for c in cansee.iter() {
            self.see_side(c);
        }
    }

    /// [`Self::see_sides`] of one square in sight.
    pub(crate) fn see_side(&mut self, c: Coord) {
        self.level.set_seenv(c, self.sides_with_view(c));
    }
}

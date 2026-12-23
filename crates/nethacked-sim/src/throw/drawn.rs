//! What C draws of an object in flight with `tmp_at` (display.c): the object
//! on each square it passes, one at a time.

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::SeenObject;
use nethacked_types::Coord;

use super::flight::isok;
use super::Shot;
use crate::events::{Flown, GameEvent};
use crate::world::SimulationWorld;

/// C's `tmp_at` of one flight, from its start (`DISP_FLASH`, or `DISP_TETHER`
/// with `tether`) to `DISP_END`.
pub(crate) struct FlightDraw {
    /// C `obj_to_glyph(obj)` at the start; `None` for an object that is gone.
    object: Option<SeenObject>,
    /// A tethered weapon is shown on squares out of sight too.
    tether: bool,
    squares: Vec<Coord>,
    /// The flight goes before the blows it ended in.
    first: usize,
}

impl FlightDraw {
    /// C `tmp_at(DISP_END, 0)`: the flight becomes an event, if any of it
    /// was drawn.
    pub(crate) fn end(self, events: &mut Vec<GameEvent>) {
        let Some(object) = self.object.filter(|_| !self.squares.is_empty()) else {
            return;
        };
        let flight = GameEvent::FlightDrawn {
            object: Flown::new(object),
            squares: self.squares,
        };
        events.insert(self.first.min(events.len()), flight);
    }
}

impl SimulationWorld {
    /// C `tmp_at(DISP_FLASH, obj_to_glyph(obj))`, or `DISP_TETHER`.
    pub(crate) fn flight_draw(
        &self,
        obj: ItemId,
        tether: bool,
        events: &[GameEvent],
    ) -> FlightDraw {
        let there = self.arena.items.contains_key(obj);
        FlightDraw {
            object: there.then(|| self.seen_object(obj, false)),
            tether,
            squares: Vec::new(),
            first: events.len(),
        }
    }

    /// C `tmp_at(x, y)`: the object on the next square, once if it stays.
    pub(crate) fn draw_flight_at(&self, draw: &mut FlightDraw, at: Coord) {
        if (draw.tether || self.cansee(at)) && draw.squares.last() != Some(&at) {
            draw.squares.push(at);
        }
    }

    /// The flight of `obj` back to `to`: from `from` against `(dx, dy)`, the
    /// way it came.
    // C: dothrow.c sho_obj_return_to_u, and the loop of mthrowu.c return_from_mtoss
    pub(crate) fn draw_flight_back(
        &self,
        obj: ItemId,
        (from, to): (Coord, Coord),
        (dx, dy): (isize, isize),
        tether: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if from == to || (dx, dy) == (0, 0) {
            return;
        }
        let mut draw = self.flight_draw(obj, tether, events);
        let mut at = Some(from);
        while let Some(c) = at.filter(|&c| c != to) {
            self.draw_flight_at(&mut draw, c);
            at = isok(c.x as isize - dx, c.y as isize - dy);
        }
        draw.end(events);
    }

    /// C `sho_obj_return_to_u(obj)`, or a tethered weapon's
    /// `tmp_at(DISP_END, BACKTRACK)`: the thrown `obj` flies back to her.
    // C: dothrow.c sho_obj_return_to_u
    pub(super) fn sho_obj_return_to_u(
        &self,
        obj: ItemId,
        shot: &Shot,
        events: &mut Vec<GameEvent>,
    ) {
        let (hero, end) = (self.hero_coord(), shot.bhitpos);
        // might already be our location (bounced off a wall)
        if end == hero {
            return;
        }
        if let Some(last) = isok(end.x as isize - shot.dx, end.y as isize - shot.dy) {
            let tether = self.otyp(obj) == Some(K::AKLYS);
            self.draw_flight_back(obj, (last, hero), (shot.dx, shot.dy), tether, events);
        }
    }
}

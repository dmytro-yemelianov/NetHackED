//! C `sp_lev.c`: no part of a level is without a way out of it.

use nethacked_data::ItemKindId as K;
use nethacked_types::{Coord, TrapType, COLNO, ROWNO};

use crate::monmove::isok;
use crate::splev::selection::Selection;
use crate::trap::{pits::is_hole, undestroyable_trap};
use crate::world::SimulationWorld;

impl SimulationWorld {
    fn accessible_square(&self, c: Coord) -> bool {
        self.level.get_tile(c).accessible()
    }

    /// The wall two of whose sides are the square and a place that has a way out (`ov`)
    /// becomes a secret door.
    // C: sp_lev.c generate_way_out_method
    fn sdoor_beside(&mut self, x: i32, y: i32, ov: &Selection) -> bool {
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (wx, wy) = (x + dx, y + dy);
            let (bx, by) = (wx + dx, wy + dy);
            let (Some(wall), Some(beyond)) = (isok(wx, wy), isok(bx, by)) else {
                continue;
            };
            if 0 == ov.selection_getpoint(wx, wy)
                && self.level.get_tile(wall).is_wall()
                && ov.selection_getpoint(bx, by) != 0
                && self.accessible_square(beyond)
            {
                self.wall_to_sdoor(wall);
                return true;
            }
        }
        false
    }

    /// A way out of the part of the level the square is in: a secret door, else a hole or a
    /// trap door, else a thing to escape with. `ov` is what has one.
    // C: sp_lev.c generate_way_out_method
    fn generate_way_out_method(&mut self, nx: i32, ny: i32, ov: &Selection) -> bool {
        const ESCAPEITEMS: [K; 6] = [
            K::PICK_AXE,
            K::DWARVISH_MATTOCK,
            K::WAN_DIGGING,
            K::WAN_TELEPORTATION,
            K::SCR_TELEPORTATION,
            K::RIN_TELEPORTATION,
        ];
        let mut ov2 = Selection::selection_new();
        ov2.selection_floodfill(self, nx, ny, true);
        let mut ov3 = ov2.selection_clone();
        while let Some(c) = ov3.selection_rndcoord(self, true) {
            if self.sdoor_beside(c.x as i32, c.y as i32, ov) {
                return true;
            }
        }
        if self.can_fall_thru() {
            ov3 = ov2.selection_clone();
            while let Some(c) = ov3.selection_rndcoord(self, true) {
                let typ = match self.rn2(2) {
                    0 => TrapType::TrapDoor,
                    _ => TrapType::Hole,
                };
                if self.with_events(|world, events| world.maketrap(c, typ, events)) {
                    return true;
                }
            }
        }
        if let Some(c) = ov2.selection_rndcoord(self, false) {
            let item = ESCAPEITEMS[self.rn2(6) as usize];
            self.mksobj_at(item, c, true, false);
            return true;
        }
        false
    }

    /// Every part of the level that no stairs, hole, portal or door leads out of gets a way out.
    // C: sp_lev.c ensure_way_out
    pub fn ensure_way_out(&mut self) {
        let mut ov = Selection::selection_new();
        self.set_selection_floodfillchk(SimulationWorld::floodfillchk_match_accessible);
        let dnum = self.u_uz().dnum;
        for stway in self.level.stairs.iter().filter(|s| s.tolev.0 == dnum) {
            ov.selection_floodfill(self, stway.sx.into(), stway.sy.into(), true);
        }
        for ttmp in self.level.traps.values() {
            let (x, y) = (ttmp.coord.x as i32, ttmp.coord.y as i32);
            if (undestroyable_trap(ttmp.trap_type) || is_hole(ttmp.trap_type))
                && 0 == ov.selection_getpoint(x, y)
            {
                ov.selection_floodfill(self, x, y, true);
            }
        }
        let squares = || (1..COLNO).flat_map(|x| (0..ROWNO).map(move |y| (x, y)));
        while let Some((x, y)) = squares().find(|&(x, y)| {
            self.accessible_square(Coord::new_unchecked(x, y))
                && 0 == ov.selection_getpoint(x as i32, y as i32)
        }) {
            let (x, y) = (x as i32, y as i32);
            // C comes back to the same square for ever when it found no way
            if !self.generate_way_out_method(x, y, &ov) {
                break;
            }
            ov.selection_floodfill(self, x, y, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oracle::Draw;
    use nethacked_arena::ItemLocation;
    use nethacked_dungeon::{Stairway, W_NONDIGGABLE, W_NONPASSWALL};
    use nethacked_types::Tile;

    const AT: fn(usize, usize) -> Coord = Coord::new_unchecked;

    /// Two rooms of three squares on row 10, the first with stairs; `between` is the ground
    /// from the first to the second, which begins at column `x`. `drawn` is what C draws.
    fn way_out(
        x: usize,
        between: Tile,
        hardfloor: bool,
        drawn: &[(&str, i64, i64)],
    ) -> SimulationWorld {
        let mut w = SimulationWorld::new_with_seed(7);
        for c in (0..COLNO).flat_map(|x| (0..ROWNO).map(move |y| AT(x, y))) {
            w.level.set_tile(c, Tile::Stone);
        }
        let traps: Vec<_> = w.level.traps.keys().copied().collect();
        for at in traps {
            w.deltrap(at, &mut Vec::new());
        }
        w.arena.items.clear();
        for c in (20..=22).chain(x..x + 3) {
            w.level.set_tile(AT(c, 10), Tile::Room);
        }
        w.level.set_tile(AT(23, 10), between);
        let tolev = (w.u_uz().dnum, 2);
        #[rustfmt::skip]
        let stairs = Stairway { sx: 20, sy: 10, tolev, up: false, isladder: false, u_traversed: false };
        w.level.stairs = vec![stairs];
        w.level.flags.hardfloor = hardfloor;
        w.in_mklev = true;
        let draw = |&(func, arg, result): &(&str, i64, i64)| Draw {
            func: func.into(),
            args: vec![arg],
            result,
            site: "way_out test".into(),
        };
        w.attach_tape(drawn.iter().map(draw).collect());
        w.ensure_way_out();
        assert_eq!(w.tape_left(), 0);
        w
    }

    /// A square next to no wall is drawn first and left out; the next one has the door.
    #[test]
    fn a_closed_room_beside_another_gets_a_secret_door() {
        let w = way_out(24, Tile::VWALL, false, &[("rn2", 3, 2), ("rn2", 2, 0)]);
        assert!(matches!(
            w.level.get_tile(AT(23, 10)),
            Tile::SecretDoor { .. }
        ));
        assert!(w.level.traps.is_empty() && w.arena.items.is_empty());
    }

    /// Without a wall to open, the squares are drawn anew for a hole or a trap door.
    #[test]
    fn a_far_room_gets_a_hole_or_a_trap_door() {
        for (roll, trap) in [(0, TrapType::TrapDoor), (1, TrapType::Hole)] {
            let door = [("rn2", 3, 0), ("rn2", 2, 0), ("rn2", 1, 0)];
            let hole = [("rn2", 3, 1), ("rn2", 2, roll), ("rn2", 4, 1)];
            let w = way_out(30, Tile::Stone, false, &[door, hole].concat());
            let traps: Vec<_> = w.level.traps.values().collect();
            assert_eq!((traps.len(), traps[0].trap_type), (1, trap));
            assert_eq!(traps[0].coord, AT(31, 10));
            assert!(w.arena.items.is_empty());
        }
    }

    /// Where nothing falls through the floor, a thing to escape with lies on a drawn square.
    #[test]
    fn a_far_room_over_a_hard_floor_gets_a_thing_to_escape_with() {
        let door = [("rn2", 3, 0), ("rn2", 2, 0), ("rn2", 1, 0)];
        let item = [("rn2", 3, 2), ("rn2", 6, 0), ("rnd", 2, 1)];
        let worn = [
            ("rn2", 100, 1),
            ("rn2", 80, 1),
            ("rn2", 80, 1),
            ("rn2", 1000, 1),
        ];
        let w = way_out(30, Tile::Stone, true, &[&door[..], &item, &worn].concat());
        assert!(w.level.traps.is_empty());
        let made: Vec<_> = w.arena.items.iter().collect();
        assert_eq!(made.len(), 1);
        assert_eq!(w.otyp(made[0].0), Some(K::PICK_AXE));
        assert_eq!(made[0].1.location, ItemLocation::Floor(AT(32, 10)));
    }

    /// Two rooms with a wall between them: the wall next to the square, with the part that has
    /// a way out beyond it, is a secret door, and what kept it whole is the door's mask.
    #[test]
    fn a_wall_between_two_rooms_becomes_a_secret_door() {
        for info in [0, W_NONDIGGABLE, W_NONPASSWALL] {
            let mut w = SimulationWorld::new_with_seed(7);
            let at = Coord::new_unchecked;
            for x in 20..=26 {
                w.level.set_tile(at(x, 10), Tile::Room);
            }
            w.level.set_tile(at(23, 10), Tile::VWALL);
            w.level.set_wall_info(at(23, 10), info);
            let mut ov = Selection::selection_new();
            assert!(!w.sdoor_beside(24, 10, &ov), "nothing has a way out");
            ov.selection_setpoint(22, 10, 1);
            assert!(!w.sdoor_beside(25, 10, &ov), "the wall is too far");
            assert!(w.sdoor_beside(24, 10, &ov));
            let door = Tile::SecretDoor {
                locked: info == W_NONDIGGABLE,
                trapped: info == W_NONPASSWALL,
            };
            assert_eq!(*w.level.get_tile(at(23, 10)), door);
        }
    }
}

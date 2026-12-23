//! C `sp_lev.c`: no part of a level is without a way out of it.

use nethacked_data::ItemKindId as K;
use nethacked_types::{Coord, TrapType, COLNO, ROWNO};

use crate::monmove::isok;
use crate::splev::selection::Selection;
use crate::trap::{pits::is_hole, undestroyable_trap};
use crate::world::{NhRect, SimulationWorld};

/// An empty selection of the whole level. E1 has it as a method.
// C: selvar.c selection_new
fn selection_new() -> Selection {
    Selection {
        wid: COLNO as i32,
        hei: ROWNO as i32,
        bounds_dirty: false,
        bounds: NhRect {
            lx: COLNO as i16,
            ly: ROWNO as i16,
            hx: 0,
            hy: 0,
        },
        map: vec![1; COLNO * ROWNO],
    }
}

/// Whether the square is in the selection. E1 has it as a method.
// C: selvar.c selection_getpoint
fn getpoint(sel: &Selection, x: i32, y: i32) -> bool {
    let inside = x >= 0 && y >= 0 && x < sel.wid && y < sel.hei;
    let i = (sel.wid * y + x) as usize;
    inside && sel.map.get(i).is_some_and(|&c| c != 1)
}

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
            if !getpoint(ov, wx, wy)
                && self.level.get_tile(wall).is_wall()
                && getpoint(ov, bx, by)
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
        let mut ov2 = selection_new();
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
        let mut ov = selection_new();
        self.set_selection_floodfillchk(SimulationWorld::floodfillchk_match_accessible);
        let dnum = self.u_uz().dnum;
        for stway in self.level.stairs.iter().filter(|s| s.tolev.0 == dnum) {
            ov.selection_floodfill(self, stway.sx.into(), stway.sy.into(), true);
        }
        for ttmp in self.level.traps.values() {
            let (x, y) = (ttmp.coord.x as i32, ttmp.coord.y as i32);
            if (undestroyable_trap(ttmp.trap_type) || is_hole(ttmp.trap_type))
                && !getpoint(&ov, x, y)
            {
                ov.selection_floodfill(self, x, y, true);
            }
        }
        let squares = || (1..COLNO).flat_map(|x| (0..ROWNO).map(move |y| (x, y)));
        while let Some((x, y)) = squares().find(|&(x, y)| {
            self.accessible_square(Coord::new_unchecked(x, y)) && !getpoint(&ov, x as i32, y as i32)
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
    use nethacked_dungeon::{W_NONDIGGABLE, W_NONPASSWALL};
    use nethacked_types::Tile;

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
            let mut ov = selection_new();
            assert!(!w.sdoor_beside(24, 10, &ov), "nothing has a way out");
            ov.map[COLNO * 10 + 22] = 2;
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

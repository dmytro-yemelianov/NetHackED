//! C `mklev.c`'s doors: `dodoor`, `dosdoor`, `add_door`, `okdoor`, `bydoor`, `chk_okdoor` and
//! `maybe_sdoor`. A door's state is its `Tile`.

use nethacked_data::MonsterSpeciesId as Pm;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_dungeon::room::MAXNROFROOMS;
use nethacked_dungeon::Room;
use nethacked_types::{Coord, DoorState, Tile};

use super::corridor::at;
use super::topology::{is_any_door, is_obstructed};
use crate::events::GameEvent;
use crate::makemon::ClassPick;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `dodoor(x, y, aroom)`: a door, or below the second level now and then a secret one.
    // C: mklev.c dodoor
    pub(super) fn dodoor(&mut self, at: Coord, aroom: usize, events: &mut Vec<GameEvent>) {
        let sdoor = self.maybe_sdoor(8);
        self.dosdoor(at, aroom, sdoor, events);
    }

    /// C `maybe_sdoor(chance)`: below the second level, one time in `chance` (at least two).
    // C: mklev.c maybe_sdoor
    pub(super) fn maybe_sdoor(&mut self, chance: u32) -> bool {
        self.cur_depth() > 2 && self.rn2(chance.max(2)) == 0
    }

    /// C `dosdoor(x, y, aroom, type)`: a door of room `aroom` at `at`, secret (`sdoor`) only
    /// in a wall; open, closed, locked, trapped or none by chance, and a shop's always open.
    // not modelled: on_level (Is_rogue_level), the Rogue level's doorless doors (M6)
    // C: mklev.c dosdoor
    pub(super) fn dosdoor(
        &mut self,
        at: Coord,
        aroom: usize,
        sdoor: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let shdoor = !self.in_rooms(at, SHOPBASE).is_empty();
        let sdoor = sdoor && matches!(self.level.get_tile(at), Tile::Wall { .. });
        let tile = if sdoor {
            let locked = shdoor || self.rn2(5) == 0;
            let trapped = !shdoor && self.level_difficulty_here() >= 4 && self.rn2(20) == 0;
            Tile::SecretDoor { locked, trapped }
        } else {
            self.door_tile(shdoor, at, events)
        };
        self.level.set_tile(at, tile);
        self.add_door(at, aroom);
    }

    /// `dosdoor`'s door: its state by chance, trapped now and then, and deeper down a trapped
    /// one a mimic instead.
    // C: mklev.c dosdoor
    fn door_tile(&mut self, shdoor: bool, at: Coord, events: &mut Vec<GameEvent>) -> Tile {
        if self.rn2(3) != 0 {
            let state = if shdoor {
                DoorState::Open
            } else {
                DoorState::NoDoor
            };
            return Tile::Door {
                state,
                trapped: false,
            };
        }
        let state = if self.rn2(5) == 0 {
            DoorState::Open
        } else if self.rn2(6) == 0 {
            DoorState::Locked
        } else {
            DoorState::Closed
        };
        let trapped = state != DoorState::Open
            && !shdoor
            && self.level_difficulty_here() >= 5
            && self.rn2(25) == 0;
        if trapped && self.level_difficulty_here() >= 9 && self.rn2(5) == 0 && !self.mimics_gone() {
            // the trapped door is a mimic, and its doorway has no door
            self.level.set_tile(
                at,
                Tile::Door {
                    state: DoorState::NoDoor,
                    trapped: false,
                },
            );
            let mimic = self.mkclass('m' /* S_MIMIC */, ClassPick::default());
            if let Some(mon) = self.makemon(mimic, Some(at), MmFlags::NONE, events) {
                self.set_mimic_sym(mon);
            }
            return Tile::Door {
                state: DoorState::NoDoor,
                trapped: false,
            };
        }
        // not modelled: what a trapped door does when it is opened (M6)
        Tile::Door { state, trapped }
    }

    /// C `level_difficulty()` of the level being made.
    pub(super) fn level_difficulty_here(&self) -> i32 {
        self.level_difficulty(self.current_branch, self.depth)
    }

    /// C's three mimics are all `G_GONE`.
    fn mimics_gone(&self) -> bool {
        [Pm::SMALL_MIMIC, Pm::LARGE_MIMIC, Pm::GIANT_MIMIC]
            .into_iter()
            .all(|pm| self.species_index(pm).is_some_and(|m| self.is_gone(m)))
    }

    /// C `add_door(x, y, aroom)`: `at` among room `aroom`'s doors, which stay together in the
    /// level's `doors`.
    // C's alloc_doors: the engine's doors grow as they need
    // C: mklev.c add_door
    pub fn add_door(&mut self, at: Coord, aroom: usize) {
        let room = *self.svr_room(aroom).expect("a room of the level");
        let (first, count) = (room.fdoor as usize, room.doorct as usize);
        if self
            .level
            .doors
            .iter()
            .skip(first)
            .take(count)
            .any(|&d| d == at)
        {
            return;
        }
        let fdoor = if count == 0 {
            self.level.doors.len() as i32
        } else {
            room.fdoor
        };
        let r = self.mkroom_mut(aroom);
        r.fdoor = fdoor;
        r.doorct += 1;
        let later = |broom: &mut Room| {
            if broom.doorct != 0 && broom.fdoor >= fdoor {
                broom.fdoor += 1;
            }
        };
        let nroom = self.level.rooms.len();
        let subrooms = self.mklev_globals.subrooms.iter_mut();
        let all = self.level.rooms.iter_mut().chain(subrooms).enumerate();
        all.filter(|(i, _)| room_index(*i, nroom) != aroom)
            .for_each(|(_, broom)| later(broom));
        self.level.doors.insert(fdoor as usize, at);
    }

    /// C `svr.rooms[idx]` to change, or past `MAXNROFROOMS` a subroom.
    fn mkroom_mut(&mut self, idx: usize) -> &mut Room {
        if idx <= MAXNROFROOMS {
            &mut self.level.rooms[idx]
        } else {
            &mut self.mklev_globals.subrooms[idx - MAXNROFROOMS - 1]
        }
    }

    /// C `okdoor(x, y)`: a door may go in the wall at `x, y`, which has a way through next to
    /// it and no door by it.
    // C: mklev.c okdoor
    pub(super) fn okdoor(&self, x: i32, y: i32) -> bool {
        let near_door = self.bydoor(x, y);
        let way = |dx: i32, dy: i32| {
            self.tile_xy(x + dx, y + dy)
                .is_some_and(|t| !is_obstructed(t))
        };
        self.is_hv_wall(x, y) && (way(-1, 0) || way(1, 0) || way(0, -1) || way(0, 1)) && !near_door
    }

    /// C `bydoor(x, y)`: a door or secret door is next to `x, y`.
    // C: mklev.c bydoor
    pub(crate) fn bydoor(&self, x: i32, y: i32) -> bool {
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .any(|(dx, dy)| self.tile_xy(x + dx, y + dy).is_some_and(is_any_door))
    }

    /// C `chk_okdoor(x, y)`: a door at `x, y` does not stand between solid rock and a way
    /// through (the check `mklev_sanity_check` makes).
    // C: mklev.c chk_okdoor
    pub fn chk_okdoor(&self, x: i32, y: i32, scorr: &super::Scorr) -> bool {
        if !matches!(self.tile_xy(x, y), Some(Tile::Door { .. })) {
            return true;
        }
        // C's `typ <= TREE`: stone, not a secret corridor, or a wall
        let solid = |x: i32, y: i32| match self.tile_xy(x, y) {
            None => None,
            Some(Tile::Wall { .. }) => Some(true),
            Some(_) => Some(self.is_stone(x, y, scorr)),
        };
        let (a, b) = if self.level.sq(at(x, y)).horizontal {
            (solid(x, y - 1), solid(x, y + 1))
        } else {
            (solid(x - 1, y), solid(x + 1, y))
        };
        !matches!(
            (a, b),
            (Some(false), Some(true)) | (Some(true), Some(false))
        )
    }

    /// C `typ == HWALL || typ == VWALL`: a wall, not a room's corner, which keeps the
    /// `horizontal` of its row.
    pub(super) fn is_hv_wall(&self, x: i32, y: i32) -> bool {
        match self.tile_xy(x, y) {
            Some(Tile::Wall { horizontal: true }) => true,
            Some(Tile::Wall { horizontal: false }) => !self.level.sq(at(x, y)).horizontal,
            _ => false,
        }
    }
}

/// The C index of the `i`th of the rooms then the subrooms.
fn room_index(i: usize, nroom: usize) -> usize {
    if i < nroom {
        i
    } else {
        MAXNROFROOMS + 1 + (i - nroom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oracle::Draw;

    // C: mklev.c:666-673 dosdoor: rn2(5) the lock, and from difficulty 4 on
    // rn2(20) the trap
    #[test]
    fn a_secret_door_is_trapped_one_time_in_twenty_deeper_down() {
        for (depth, draws, locked, trapped) in [
            (5, &[(5, 1), (20, 0)][..], false, true),
            (5, &[(5, 0), (20, 0)], true, true),
            (5, &[(5, 0), (20, 1)], true, false),
            (1, &[(5, 1)], false, false),
        ] {
            let mut w = SimulationWorld::new_with_seed(1);
            w.depth = depth;
            let room = w.level.rooms[0];
            let at = Coord::new_unchecked(room.x1 + 1, room.y1);
            w.level.set_tile(at, Tile::Wall { horizontal: true });
            let draw = |&(arg, result): &(i64, i64)| Draw {
                func: "rn2".into(),
                args: vec![arg],
                result,
                site: "test mklev.c:666".into(),
            };
            w.attach_tape(draws.iter().map(draw).collect());
            w.dosdoor(at, 0, true, &mut Vec::new());
            assert_eq!(w.tape_left(), 0);
            let sdoor = Tile::SecretDoor { locked, trapped };
            assert_eq!(*w.level.get_tile(at), sdoor, "{depth}: {draws:?}");
        }
    }
}

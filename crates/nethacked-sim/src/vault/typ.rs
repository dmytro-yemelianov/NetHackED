//! C `levl[x][y].typ` and `flags` of the squares the vault's guard changes
//! (rm.h:51-90): his fake corridor keeps them (`struct fakecorridor`'s
//! `ftyp`, `flags`) to put back. A tree or iron bars are not on its maps.

use nethacked_types::{DoorState, Tile, WallType};

/// C `STONE` (rm.h:56).
pub(super) const STONE: i8 = 0;
/// C `VWALL` (rm.h:57).
pub(super) const VWALL: i8 = 1;
/// C `HWALL` (rm.h:58).
pub(super) const HWALL: i8 = 2;
/// C `TLCORNER` (rm.h:59).
pub(super) const TLCORNER: i8 = 3;
/// C `TRCORNER` (rm.h:60).
pub(super) const TRCORNER: i8 = 4;
/// C `BLCORNER` (rm.h:61).
pub(super) const BLCORNER: i8 = 5;
/// C `BRCORNER` (rm.h:62).
pub(super) const BRCORNER: i8 = 6;
/// C `DBWALL` (rm.h:68).
pub(crate) const DBWALL: i8 = 12;
/// C `TREE` (rm.h:69).
pub(crate) const TREE: i8 = 13;
/// C `SCORR` (rm.h:71).
pub(super) const SCORR: i8 = 15;
/// C `POOL` (rm.h:72).
pub(crate) const POOL: i8 = 16;
/// C `DRAWBRIDGE_UP` (rm.h:75).
pub(super) const DRAWBRIDGE_UP: i8 = 19;
/// C `DOOR` (rm.h:79).
pub(crate) const DOOR: i8 = 23;
/// C `CORR` (rm.h:80).
pub(crate) const CORR: i8 = 24;
/// C `ROOM` (rm.h:81).
pub(super) const ROOM: i8 = 25;

/// C `D_NODOOR` (rm.h:233): an empty doorway.
pub(super) use nethacked_types::D_NODOOR;

/// C `IS_WALL(typ)` (rm.h:117).
pub(crate) fn is_wall(typ: i8) -> bool {
    typ != STONE && typ <= DBWALL
}

/// C `IS_STWALL(typ)` (rm.h:118): stone or a wall.
pub(crate) fn is_stwall(typ: i8) -> bool {
    typ <= DBWALL
}

/// C `IS_OBSTRUCTED(typ)` (rm.h:119).
pub(crate) fn is_obstructed(typ: i8) -> bool {
    typ < POOL
}

/// C `ACCESSIBLE(typ)` (rm.h:125).
pub(super) fn accessible(typ: i8) -> bool {
    typ >= DOOR
}

/// C `IS_ROOM(typ)` (rm.h:126): a room's floor, stairs or furniture.
pub(crate) fn is_room(typ: i8) -> bool {
    typ >= ROOM
}

/// C `IS_POOL(typ)` (rm.h:129).
pub(super) fn is_pool(typ: i8) -> bool {
    (POOL..=DRAWBRIDGE_UP).contains(&typ)
}

/// C's `typ` and `flags` (a door's `doormask`, an altar's `altarmask`) of
/// a square of the engine.
pub(crate) fn typ_of(t: &Tile) -> (i8, u8) {
    (t.typ() as i8, t.flags())
}

/// The square of the engine for C's `typ` and `flags` that a fake
/// corridor kept: a wall, stone, a corridor, a doorway or a room's floor.
pub(crate) fn tile_of(typ: i8, flags: u8) -> Tile {
    match typ {
        t if is_wall(t) => {
            WallType::from_typ(t as u8).map_or(Tile::DrawbridgeWall, |typ| Tile::Wall { typ })
        }
        14 => Tile::SecretDoor {
            locked: flags & 0x8 != 0,
            trapped: flags & 0x10 != 0,
        },
        CORR => Tile::Corr,
        DOOR => Tile::Door {
            state: door_state(flags),
            trapped: flags & 0x10 != 0,
        },
        t if is_room(t) => Tile::Room,
        _ => Tile::Stone,
    }
}

fn door_state(mask: u8) -> DoorState {
    match mask & 0xf {
        1 => DoorState::Broken,
        2 => DoorState::Open,
        4 => DoorState::Closed,
        8 => DoorState::Locked,
        _ => DoorState::NoDoor,
    }
}

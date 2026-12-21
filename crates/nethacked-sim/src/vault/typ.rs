//! C `levl[x][y].typ` and `flags` of the squares the vault's guard changes
//! (rm.h:51-90): his fake corridor keeps them (`struct fakecorridor`'s
//! `ftyp`, `flags`) to put back. The engine's `Tile` is coarser: a corner
//! or a tee is a wall, a tree or iron bars are not on its maps.

use nethacked_types::{Alignment, DoorState, Tile};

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
pub(super) const DBWALL: i8 = 12;
/// C `SCORR` (rm.h:71).
pub(super) const SCORR: i8 = 15;
/// C `POOL` (rm.h:72).
pub(super) const POOL: i8 = 16;
/// C `DRAWBRIDGE_UP` (rm.h:75).
pub(super) const DRAWBRIDGE_UP: i8 = 19;
/// C `DOOR` (rm.h:79).
pub(super) const DOOR: i8 = 23;
/// C `CORR` (rm.h:80).
pub(super) const CORR: i8 = 24;
/// C `ROOM` (rm.h:81).
pub(super) const ROOM: i8 = 25;

/// C `D_NODOOR` (rm.h:233): an empty doorway.
pub(super) const D_NODOOR: u8 = 0;

/// C `IS_WALL(typ)` (rm.h:117).
pub(super) fn is_wall(typ: i8) -> bool {
    typ != STONE && typ <= DBWALL
}

/// C `IS_STWALL(typ)` (rm.h:118): stone or a wall.
pub(super) fn is_stwall(typ: i8) -> bool {
    typ <= DBWALL
}

/// C `IS_OBSTRUCTED(typ)` (rm.h:119).
pub(super) fn is_obstructed(typ: i8) -> bool {
    typ < POOL
}

/// C `ACCESSIBLE(typ)` (rm.h:125).
pub(super) fn accessible(typ: i8) -> bool {
    typ >= DOOR
}

/// C `IS_ROOM(typ)` (rm.h:126): a room's floor, stairs or furniture.
pub(super) fn is_room(typ: i8) -> bool {
    typ >= ROOM
}

/// C `IS_POOL(typ)` (rm.h:129).
pub(super) fn is_pool(typ: i8) -> bool {
    (POOL..=DRAWBRIDGE_UP).contains(&typ)
}

/// C's `typ` and `flags` (a door's `doormask`, an altar's `altarmask`) of
/// a square of the engine.
pub(super) fn typ_of(t: &Tile) -> (i8, u8) {
    match t {
        Tile::Stone => (STONE, 0),
        Tile::Wall { horizontal } => (if *horizontal { HWALL } else { VWALL }, 0),
        Tile::Corr => (CORR, 0),
        Tile::Door { state, trapped } => (DOOR, doormask(*state) | if *trapped { 0x10 } else { 0 }),
        Tile::SecretDoor { locked } => (14, if *locked { 0x8 } else { 0 }),
        Tile::Stairs { .. } | Tile::BranchStairs { .. } => (26, 0),
        Tile::Altar { align } | Tile::HighAltar { align } => (32, altarmask(*align)),
        Tile::Drawbridge { open } => (if *open { 34 } else { DRAWBRIDGE_UP }, 0),
        Tile::Moat => (17, 0),
        Tile::Pool { frozen } => (if *frozen { 33 } else { POOL }, 0),
        Tile::Lava => (20, 0),
        Tile::Room | Tile::Pit { .. } => (ROOM, 0),
    }
}

/// The square of the engine for C's `typ` and `flags` that a fake
/// corridor kept: a wall, stone, a corridor, a doorway or a room's floor.
pub(super) fn tile_of(typ: i8, flags: u8) -> Tile {
    match typ {
        HWALL => Tile::Wall { horizontal: true },
        t if is_wall(t) => Tile::Wall { horizontal: false },
        14 => Tile::SecretDoor {
            locked: flags & 0x8 != 0,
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

/// C `D_BROKEN`, `D_ISOPEN`, `D_CLOSED`, `D_LOCKED` (rm.h:234-238).
fn doormask(state: DoorState) -> u8 {
    match state {
        DoorState::NoDoor => D_NODOOR,
        DoorState::Broken => 1,
        DoorState::Open => 2,
        DoorState::Closed => 4,
        DoorState::Locked => 8,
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

/// C `AM_CHAOTIC`, `AM_NEUTRAL`, `AM_LAWFUL` (align.h:30-32).
fn altarmask(a: Alignment) -> u8 {
    match a {
        Alignment::Chaotic => 1,
        Alignment::Neutral => 2,
        Alignment::Lawful => 4,
        Alignment::Unaligned => 0,
    }
}

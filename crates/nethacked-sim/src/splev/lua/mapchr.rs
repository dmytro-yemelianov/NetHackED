//! C `nhlua.c`: the map characters of the level files and C's `typ` of a square (rm.h
//! `enum levl_typ_types`).

use nethacked_types::{DoorState, Tile, WallType};

pub const STONE: i8 = 0;
pub const HWALL: i8 = 2;
pub const CROSSWALL: i8 = 7;
pub const MOAT: i8 = 17;
pub const LAVAPOOL: i8 = 20;
pub const DOOR: i8 = 23;
pub const ROOM: i8 = 25;
/// C `MAX_TYPE` (rm.h): the map character `x`, "see-through".
pub const MAX_TYPE: i8 = 37;
/// C `MATCH_WALL` (rm.h): the map character `w`, stone or any wall.
pub const MATCH_WALL: i8 = 38;
/// C `INVALID_TYPE` (sp_lev.h): no map character.
pub const INVALID_TYPE: i8 = 127;

/// C `char2typ[]`: the first row with the character, or with the type, counts.
// C: nhlua.c char2typ
const CHAR2TYP: [(char, i8); 34] = [
    (' ', STONE),
    ('#', 24),
    ('.', ROOM),
    ('-', HWALL),
    ('-', 3),
    ('-', 4),
    ('-', 5),
    ('-', 6),
    ('-', CROSSWALL),
    ('-', 8),
    ('-', 9),
    ('-', 10),
    ('-', 11),
    ('-', 12),
    ('|', 1),
    ('+', DOOR),
    ('A', 35),
    ('C', 36),
    ('S', 14),
    ('H', 15),
    ('{', 28),
    ('\\', 29),
    ('K', 30),
    ('}', MOAT),
    ('P', 16),
    ('L', 20),
    ('Z', 21),
    ('I', 33),
    ('W', 18),
    ('T', 13),
    ('F', 22),
    ('x', MAX_TYPE),
    ('B', CROSSWALL),
    ('w', MATCH_WALL),
];

/// The type a map character stands for; [`INVALID_TYPE`] when none.
// C: nhlua.c splev_chr2typ
pub fn splev_chr2typ(c: char) -> i8 {
    let row = CHAR2TYP.iter().find(|(ch, _)| *ch == c);
    row.map_or(INVALID_TYPE, |&(_, typ)| typ)
}

/// The type of a string of one map character.
// C: nhlua.c check_mapchr
pub fn check_mapchr(s: &str) -> i8 {
    let mut chars = s.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => splev_chr2typ(c),
        _ => INVALID_TYPE,
    }
}

/// The map character of a type; `x` when it has none.
// C: nhlua.c splev_typ2chr
pub fn splev_typ2chr(typ: i8) -> char {
    let mut rows = CHAR2TYP.iter().take_while(|(_, t)| *t < MAX_TYPE);
    rows.find(|(_, t)| *t == typ).map_or('x', |&(ch, _)| ch)
}

/// The square of C's `typ` with its `flags` 0: what `levl[x][y].typ = typ` makes of blank
/// stone, and what `set_levltyp` is given. `None` for a number that is no type of a square
/// ([`MAX_TYPE`] and up), which C's `set_levltyp` refuses.
pub fn tile_of_typ(typ: i8) -> Option<Tile> {
    let (looted, warned, blessed) = (false, false, false);
    Some(match typ {
        0 => Tile::Stone,
        12 => Tile::DrawbridgeWall,
        1..=11 => Tile::Wall {
            typ: WallType::from_typ(typ as u8)?,
        },
        13 => Tile::Tree {
            looted,
            swarm: false,
        },
        14 => Tile::SecretDoor {
            locked: false,
            trapped: false,
        },
        15 => Tile::SecretCorr,
        16 => Tile::Pool,
        17 => Tile::Moat,
        18 => Tile::Water,
        19 | 34 => Tile::drawbridge_of(typ == 34, 0),
        20 => Tile::Lava,
        21 => Tile::LavaWall,
        22 => Tile::IronBars,
        23 => Tile::Door {
            state: DoorState::NoDoor,
            trapped: false,
        },
        24 => Tile::Corr,
        25 => Tile::Room,
        26 => Tile::Stairs { up: false },
        27 => Tile::Ladder { up: false },
        28 => Tile::Fountain {
            looted,
            warned,
            blessed,
        },
        29 => Tile::Throne { looted },
        30 => Tile::Sink {
            pudding: false,
            dishwasher: false,
            ring: false,
        },
        31 => Tile::Grave {
            disturbed: false,
            empty: false,
        },
        32 => Tile::Altar {
            align: nethacked_types::Alignment::Unaligned,
            shrine: false,
            sanctum: false,
        },
        // C leaves `icedpool` 0, and melt_ice (zap.c:5051) makes a moat of all but ICED_POOL
        33 => Tile::Ice { was_moat: true },
        35 => Tile::Air,
        36 => Tile::Cloud,
        _ => return None,
    })
}

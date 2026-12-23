//! The two bytes of a cell in the compact codec: the tile's code, then the
//! flags its variant carries.

use nethacked_types::{Alignment, BranchId, DoorState, Tile, WallType};

/// The code of [`Tile::BranchStairs`], whose level and `up` ride a side
/// table.
pub(crate) const BRANCH_STAIRS: u8 = 7;

/// A door's flags: the state in the low bits, and `trapped`.
const DOOR_STATES: [DoorState; 5] = [
    DoorState::Open,
    DoorState::Closed,
    DoorState::Locked,
    DoorState::Broken,
    DoorState::NoDoor,
];
const TRAPPED: u8 = 0x10;
/// An altar's flags: the alignment in the low bits, and these.
const SHRINE: u8 = 0x04;
const SANCTUM: u8 = 0x08;
/// A drawbridge's flags: C's `drawbridgemask`, and `DRAWBRIDGE_DOWN`.
const OPEN: u8 = 0x20;

const ALIGNMENTS: [Alignment; 4] = [
    Alignment::Lawful,
    Alignment::Neutral,
    Alignment::Chaotic,
    Alignment::Unaligned,
];

fn index_of<T: PartialEq>(table: &[T], value: &T) -> u8 {
    table.iter().position(|v| v == value).unwrap_or(0) as u8
}

fn from_index<T: Copy>(table: &[T], index: u8, what: &str) -> Result<T, String> {
    (table.get(index as usize).copied()).ok_or_else(|| format!("unknown {what}"))
}

pub(crate) fn branch_from(index: u8) -> Result<BranchId, String> {
    from_index(&BranchId::ALL, index, "branch")
}

/// The flags, the first of `set` in bit 0.
fn bits<const N: usize>(set: [bool; N]) -> u8 {
    (set.iter().enumerate()).fold(0, |all, (i, on)| all | (u8::from(*on) << i))
}

pub(crate) fn encode_tile(tile: &Tile) -> [u8; 2] {
    let (code, flags) = match *tile {
        Tile::Stone => (0, 0),
        Tile::Wall { typ } => (1, typ as u8),
        Tile::Corr => (2, 0),
        Tile::Room => (3, 0),
        Tile::Door { state, trapped } => {
            let flags = index_of(&DOOR_STATES, &state);
            (4, flags | if trapped { TRAPPED } else { 0 })
        }
        Tile::SecretDoor { locked, trapped } => (5, bits([locked, trapped])),
        Tile::Stairs { up } => (6, bits([up])),
        Tile::BranchStairs { branch, .. } => (BRANCH_STAIRS, branch as u8),
        Tile::Altar {
            align,
            shrine,
            sanctum,
        } => {
            let flags = index_of(&ALIGNMENTS, &align);
            let shrine = if shrine { SHRINE } else { 0 };
            (8, flags | shrine | if sanctum { SANCTUM } else { 0 })
        }
        Tile::Drawbridge { open, .. } => (9, tile.flags() | if open { OPEN } else { 0 }),
        Tile::DrawbridgeWall => (10, 0),
        Tile::Moat => (11, 0),
        Tile::Pool => (12, 0),
        Tile::Lava => (13, 0),
        Tile::SecretCorr => (14, 0),
        Tile::Water => (15, 0),
        Tile::LavaWall => (16, 0),
        Tile::IronBars => (17, 0),
        Tile::Ladder { up } => (18, bits([up])),
        Tile::Fountain {
            looted,
            warned,
            blessed,
        } => (19, bits([looted, warned, blessed])),
        Tile::Throne { looted } => (20, bits([looted])),
        Tile::Sink {
            pudding,
            dishwasher,
            ring,
        } => (21, bits([pudding, dishwasher, ring])),
        Tile::Tree { looted, swarm } => (22, bits([looted, swarm])),
        Tile::Grave { disturbed, empty } => (23, bits([disturbed, empty])),
        Tile::Ice { was_moat } => (24, bits([was_moat])),
        Tile::Air => (25, 0),
        Tile::Cloud => (26, 0),
    };
    [code, flags]
}

/// Every tile but [`Tile::BranchStairs`].
pub(crate) fn decode_tile([code, flags]: [u8; 2]) -> Result<Tile, String> {
    let on = |i: u8| flags & (1 << i) != 0;
    Ok(match code {
        0 => Tile::Stone,
        1 => Tile::Wall {
            typ: WallType::from_typ(flags).ok_or("unknown wall type")?,
        },
        2 => Tile::Corr,
        3 => Tile::Room,
        4 => Tile::Door {
            state: from_index(&DOOR_STATES, flags & !TRAPPED, "door state")?,
            trapped: flags & TRAPPED != 0,
        },
        5 => Tile::SecretDoor {
            locked: on(0),
            trapped: on(1),
        },
        6 => Tile::Stairs { up: on(0) },
        8 => Tile::Altar {
            align: from_index(&ALIGNMENTS, flags & !(SHRINE | SANCTUM), "alignment")?,
            shrine: flags & SHRINE != 0,
            sanctum: flags & SANCTUM != 0,
        },
        9 => Tile::drawbridge_of(flags & OPEN != 0, flags & !OPEN),
        10 => Tile::DrawbridgeWall,
        11 => Tile::Moat,
        12 => Tile::Pool,
        13 => Tile::Lava,
        _ => return decode_terrain(code, on),
    })
}

fn decode_terrain(code: u8, on: impl Fn(u8) -> bool) -> Result<Tile, String> {
    Ok(match code {
        14 => Tile::SecretCorr,
        15 => Tile::Water,
        16 => Tile::LavaWall,
        17 => Tile::IronBars,
        18 => Tile::Ladder { up: on(0) },
        19 => Tile::Fountain {
            looted: on(0),
            warned: on(1),
            blessed: on(2),
        },
        20 => Tile::Throne { looted: on(0) },
        21 => Tile::Sink {
            pudding: on(0),
            dishwasher: on(1),
            ring: on(2),
        },
        22 => Tile::Tree {
            looted: on(0),
            swarm: on(1),
        },
        23 => Tile::Grave {
            disturbed: on(0),
            empty: on(1),
        },
        24 => Tile::Ice { was_moat: on(0) },
        25 => Tile::Air,
        26 => Tile::Cloud,
        _ => return Err("unknown tile variant".into()),
    })
}

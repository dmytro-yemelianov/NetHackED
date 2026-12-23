//! C's `levl[x][y].flags` of a [`Tile`] (rm.h).

use crate::{Alignment, DoorState, Tile};

/// C `ICED_POOL`, `ICED_MOAT` (rm.h).
const ICED_POOL: u8 = 0x08;
const ICED_MOAT: u8 = 0x10;

// The states of a door in its `doormask` (rm.h:233-240); a `SecretDoor` has `D_LOCKED` and
// `D_TRAPPED` too.
pub const D_NODOOR: u8 = 0;
pub const D_BROKEN: u8 = 1;
pub const D_ISOPEN: u8 = 2;
pub const D_CLOSED: u8 = 4;
pub const D_LOCKED: u8 = 8;
pub const D_TRAPPED: u8 = 16;
/// Only what a level file asks for: `doormask` has no bit for it.
pub const D_SECRET: u8 = 32;

impl Tile {
    /// The `flags` of a square of this tile: a door's `doormask`, an altar's
    /// `altarmask`, a drawbridge's `drawbridgemask`, the looted bits of
    /// furniture, what an ice square covers.
    /// A fountain's `blessedftn` and a grave's `disturbed` are C's
    /// `horizontal`, not `flags`.
    pub fn flags(&self) -> u8 {
        match *self {
            Tile::Door { state, trapped } => {
                let mask = match state {
                    DoorState::NoDoor => 0,
                    DoorState::Broken => 0x01,
                    DoorState::Open => 0x02,
                    DoorState::Closed => 0x04,
                    DoorState::Locked => D_LOCKED,
                };
                mask | if trapped { D_TRAPPED } else { 0 }
            }
            Tile::SecretDoor { locked, trapped } => {
                (u8::from(locked) * D_LOCKED) | (u8::from(trapped) * D_TRAPPED)
            }
            // AM_CHAOTIC, AM_NEUTRAL, AM_LAWFUL, AM_SHRINE, AM_SANCTUM (align.h:30-39)
            Tile::Altar {
                align,
                shrine,
                sanctum,
            } => {
                let god = match align {
                    Alignment::Chaotic => 1,
                    Alignment::Neutral => 2,
                    Alignment::Lawful => 4,
                    Alignment::Unaligned => 0,
                };
                god | (u8::from(shrine) * 0x08) | (u8::from(sanctum) * 0x10)
            }
            Tile::Drawbridge { dir, under, .. } => dir as u8 | under as u8,
            Tile::Fountain { looted, warned, .. } => u8::from(looted) | (u8::from(warned) << 1),
            Tile::Throne { looted } => u8::from(looted),
            Tile::Sink {
                pudding,
                dishwasher,
                ring,
            } => u8::from(pudding) | (u8::from(dishwasher) << 1) | (u8::from(ring) << 2),
            Tile::Tree { looted, swarm } => u8::from(looted) | (u8::from(swarm) << 1),
            Tile::Grave { empty, .. } => u8::from(empty),
            Tile::Ice { was_moat: true } => ICED_MOAT,
            Tile::Ice { was_moat: false } => ICED_POOL,
            _ => 0,
        }
    }
}

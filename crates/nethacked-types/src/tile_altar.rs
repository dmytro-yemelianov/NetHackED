//! The engine's two kinds of altar, of C's `altarmask`.

use crate::{Alignment, Tile};

impl Tile {
    /// An altar that is no temple's shrine.
    pub const fn altar(align: Alignment) -> Tile {
        Tile::Altar {
            align,
            shrine: false,
            sanctum: false,
        }
    }

    /// A temple's altar: `AM_SHRINE`.
    // C: rm.h AM_SHRINE
    pub const fn shrine(align: Alignment) -> Tile {
        Tile::Altar {
            align,
            shrine: true,
            sanctum: false,
        }
    }

    /// A high altar: `AM_SHRINE` and `AM_SANCTUM`.
    // C: part of `lspo_altar` (sp_lev.c)
    pub const fn high_altar(align: Alignment) -> Tile {
        Tile::Altar {
            align,
            shrine: true,
            sanctum: true,
        }
    }

    /// An altar's god, and whether it is a high altar (`AM_SANCTUM`).
    pub const fn altar_of(&self) -> Option<(Alignment, bool)> {
        match *self {
            Tile::Altar { align, sanctum, .. } => Some((align, sanctum)),
            _ => None,
        }
    }
}

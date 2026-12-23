//! C `display.c`, "Wall Angle": the look of walls. `mode` says which side of
//! a wall is unfinished (`rm.wall_info`), `seen` from where the hero has seen
//! it (`rm.seenv`), and `angle` which symbol the two give.

mod angle;
mod mode;
mod seen;

pub use angle::wall_angle;
#[cfg(feature = "oracle")]
pub(crate) use mode::SDOOR;

use nethacked_data::symbols::cmap::{S_stone, S_tree};
use nethacked_types::{Coord, Tile, WallType};

use crate::world::SimulationWorld;

/// C `SV0` to `SV7` (rm.h:392): the sides a square is seen from, clockwise
/// from the lower right, and `SVALL`.
pub(crate) const SV0: u8 = 0x01;
pub(crate) const SV1: u8 = 0x02;
pub(crate) const SV2: u8 = 0x04;
pub(crate) const SV3: u8 = 0x08;
pub(crate) const SV4: u8 = 0x10;
pub(crate) const SV5: u8 = 0x20;
pub(crate) const SV6: u8 = 0x40;
pub(crate) const SV7: u8 = 0x80;
pub(crate) const SVALL: u8 = 0xff;

impl SimulationWorld {
    /// The walls and the secret doors of `back_to_glyph`, for a square seen
    /// from the sides `seenv`: the symbol, or rock where no finished side has
    /// been seen.
    // C: display.c back_to_glyph
    pub(crate) fn wall_sym(&self, c: Coord, seenv: u8) -> usize {
        let typ = match self.level.get_tile(c) {
            Tile::Wall { typ } => *typ,
            // C's arboreal_sdoor is candig (rm.h:224)
            Tile::SecretDoor { .. } if self.level.sq(c).candig => return S_tree,
            Tile::SecretDoor { .. } if self.rm_horizontal(c) => WallType::Horizontal,
            Tile::SecretDoor { .. } => WallType::Vertical,
            _ => return S_stone,
        };
        match seenv {
            0 => S_stone,
            _ => wall_angle(typ, self.level.sq(c).wall_mode, seenv),
        }
    }
}

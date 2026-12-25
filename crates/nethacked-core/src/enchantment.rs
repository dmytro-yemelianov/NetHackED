//! The erosion of an item.
//!
//! Modeled in Lean 4 (`NetMechanics.Enchantment`).

pub const MAX_EROSION: u8 = 4;

/// Applies corrosive exposure (acid, rust, fire, water).
/// Proven in the Lean 4 model to be monotonic and preserve proofed items.
pub fn apply_erosion(cur_erosion: u8, proofed: bool) -> u8 {
    if proofed {
        cur_erosion
    } else if cur_erosion < MAX_EROSION {
        cur_erosion + 1
    } else {
        cur_erosion
    }
}

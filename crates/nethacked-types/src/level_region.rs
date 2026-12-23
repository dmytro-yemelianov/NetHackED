//! C's `enum level_region_types` (dungeon.h).

use serde::{Deserialize, Serialize};

/// The kinds of a region of a level: where one arrives, and the zones a kind is kept out of.
/// The values are C's.
// C: dungeon.h level_region_types
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LevelRegionType {
    #[default]
    DownStair = 0,
    UpStair = 1,
    Portal = 2,
    Branch = 3,
    Tele = 4,
    UpTele = 5,
    DownTele = 6,
    MonGen = 7,
}

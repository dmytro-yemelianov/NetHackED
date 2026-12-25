//! `losehp` of an exploding wand, and `Maybe_Half_Phys`.

use super::*;

/// C `Maybe_Half_Phys(dmg)` (`hack.h:1236-1237`): `half ? (dmg+1)/2 : dmg`,
/// truncating division as in C; for `dmg >= 1` this is `ceil(dmg/2) >= 1`.
pub fn maybe_half_phys(dmg: i32, half: bool) -> i32 {
    if half {
        (dmg + 1) / 2
    } else {
        dmg
    }
}

/// C `svk.killer.format` values (`hack.h:602-604`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KillerFormat {
    /// `KILLED_BY_AN`
    KilledByAn,
    /// `KILLED_BY`
    KilledBy,
    /// `NO_KILLER_PREFIX`
    NoKillerPrefix,
}

/// C `backfire` killer name (`zap.c:2612`).
pub const EXPLODING_WAND_KILLER: &str = "exploding wand";

/// C `recharge` killer name (`read.c:814`).
pub const EXPLODING_RING_KILLER: &str = "exploding ring";

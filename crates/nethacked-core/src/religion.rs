//! Religion, Divine Favor, Altar Sacrifices, and Water Consecration.
//!
//! Modeled in Lean 4 (`NetMechanics.Religion`).
//! Models piety calculus, prayer cooldowns, altar conversions, and holy water consecration.

use nethacked_types::{Alignment, Buc, SacrificeResult};

/// Clamps divine favor within canonical NetHack bounds [-20, 20].
pub const fn clamp_favor(f: i32) -> i32 {
    if f > 20 {
        20
    } else if f < -20 {
        -20
    } else {
        f
    }
}

/// Decrements prayer cooldown timer by 1 turn.
// C: allmain.c moveloop_core (u.ublesscnt)
pub const fn tick_prayer_timeout(ublesscnt: i32) -> i32 {
    if ublesscnt > 0 {
        ublesscnt - 1
    } else {
        0
    }
}

/// Resolves the sacrifice of a corpse on an altar.
///
/// Matches Lean theorem `sacrifice_coaligned_increases_favor`.
pub fn resolve_sacrifice(
    favor: i32,
    gifts: i32,
    hero_align: Alignment,
    altar_align: Alignment,
    corpse_nutrition: u32,
) -> (i32, i32, SacrificeResult) {
    if hero_align != altar_align {
        // Cross-aligned altar converts to hero's alignment
        let favor = clamp_favor(favor + 2);
        return (favor, gifts, SacrificeResult::AltarConverted(hero_align));
    }
    let favor = clamp_favor(favor + if corpse_nutrition >= 200 { 3 } else { 1 });
    if favor >= 15 && gifts == 0 {
        (favor, 1, SacrificeResult::DivineGift("Excalibur".into()))
    } else {
        (favor, gifts, SacrificeResult::FavorIncreased(favor))
    }
}

/// Consecrates water into Holy Water on a co-aligned altar with positive divine favor (> 5).
///
/// Matches Lean theorem `consecrate_water_yields_blessed`.
pub fn consecrate_water(water_buc: Buc, is_coaligned: bool, favor: i32) -> Buc {
    if is_coaligned && favor > 5 {
        Buc::Blessed
    } else {
        water_buc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clamp_favor() {
        assert_eq!(clamp_favor(30), 20);
        assert_eq!(clamp_favor(-30), -20);
        assert_eq!(clamp_favor(12), 12);
    }

    #[test]
    fn test_tick_prayer_timeout() {
        assert_eq!(tick_prayer_timeout(5), 4);
        assert_eq!(tick_prayer_timeout(0), 0);
    }

    #[test]
    fn test_sacrifice_cross_aligned_converts() {
        let (favor, _, res) = resolve_sacrifice(5, 0, Alignment::Lawful, Alignment::Chaotic, 250);
        assert_eq!(res, SacrificeResult::AltarConverted(Alignment::Lawful));
        assert_eq!(favor, 7);
    }

    #[test]
    fn test_sacrifice_coaligned_increases_favor() {
        let (favor, _, res) = resolve_sacrifice(5, 0, Alignment::Neutral, Alignment::Neutral, 250);
        assert_eq!(res, SacrificeResult::FavorIncreased(8));
        assert_eq!(favor, 8);
    }

    #[test]
    fn test_sacrifice_divine_gift_at_high_piety() {
        let (favor, gifts, res) =
            resolve_sacrifice(14, 0, Alignment::Lawful, Alignment::Lawful, 300);
        assert_eq!(res, SacrificeResult::DivineGift("Excalibur".into()));
        assert_eq!(gifts, 1);
        assert_eq!(favor, 17);
    }

    #[test]
    fn test_consecrate_water_blesses_at_high_favor() {
        assert_eq!(consecrate_water(Buc::Uncursed, true, 8), Buc::Blessed);
        assert_eq!(consecrate_water(Buc::Uncursed, false, 8), Buc::Uncursed);
        assert_eq!(consecrate_water(Buc::Uncursed, true, 2), Buc::Uncursed);
    }
}

//! The timeout of prayer.
//!
//! Modeled in Lean 4 (`NetMechanics.Religion`).

/// Decrements prayer cooldown timer by 1 turn.
// C: allmain.c moveloop_core (u.ublesscnt)
pub const fn tick_prayer_timeout(ublesscnt: i32) -> i32 {
    if ublesscnt > 0 {
        ublesscnt - 1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tick_prayer_timeout() {
        assert_eq!(tick_prayer_timeout(5), 4);
        assert_eq!(tick_prayer_timeout(0), 0);
    }
}

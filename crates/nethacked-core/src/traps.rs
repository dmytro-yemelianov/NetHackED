use nethacked_types::{TrapRecord, TrapType};

/// Whether stepping on `trap` triggers it. C: part of `dotrap` (trap.c).
///
/// `flying_or_levitating` models `check_in_air` (trap.c): it avoids
/// floor traps only. `rn2_5` is the C `rn2(5)` draw (range `0..5`; larger
/// values are reduced mod 5, never panics); a seen trap is escaped when it
/// is 0 (`already_seen && !rn2(5)`).
pub fn can_trigger_trap(trap: &TrapRecord, flying_or_levitating: bool, rn2_5: u32) -> bool {
    if flying_or_levitating && trap.trap_type.floor_trigger() {
        return false;
    }
    if trap.tseen && rn2_5 % 5 == 0 {
        return false;
    }
    true
}

/// Triggers `trap` if [`can_trigger_trap`] allows,
/// revealing a hidden trap. Returns the triggered type.
pub fn trigger_trap(
    trap: &mut TrapRecord,
    flying_or_levitating: bool,
    rn2_5: u32,
) -> Option<TrapType> {
    if can_trigger_trap(trap, flying_or_levitating, rn2_5) {
        trap.tseen = true;
        Some(trap.trap_type)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Coord;

    fn rec(t: TrapType, tseen: bool) -> TrapRecord {
        let mut trap = TrapRecord::new(t, Coord::new_unchecked(0, 0));
        trap.tseen = tseen;
        trap
    }

    #[test]
    fn flying_avoids_arrow_not_web() {
        assert!(!can_trigger_trap(&rec(TrapType::Arrow, false), true, 1));
        assert!(can_trigger_trap(&rec(TrapType::Web, false), true, 1));
    }

    #[test]
    fn seen_trap_escaped_iff_roll_zero() {
        let t = rec(TrapType::Teleport, true);
        assert!(!can_trigger_trap(&t, false, 0));
        for r in 1..5 {
            assert!(can_trigger_trap(&t, false, r));
        }
        // Hidden traps are never escaped by the roll.
        assert!(can_trigger_trap(&rec(TrapType::Teleport, false), false, 0));
    }
}

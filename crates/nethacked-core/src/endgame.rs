//! Castle Drawbridge Mechanics.
//!
//! Modeled in Lean 4 (`NetMechanics.Endgame`).
//! Models drawbridge raising/lowering and crushing damage.

use nethacked_types::{DrawbridgeState, DrawbridgeTransition};

/// Toggles drawbridge state between Open (lowered) and Closed (raised portcullis).
///
/// Matches Lean theorem `raise_crushes_occupant_fatal`.
pub fn toggle_drawbridge(
    current: DrawbridgeState,
    has_occupant: bool,
) -> (DrawbridgeState, DrawbridgeTransition) {
    match current {
        DrawbridgeState::Closed => (DrawbridgeState::Open, DrawbridgeTransition::Lowered),
        DrawbridgeState::Open => {
            let crushed_damage = if has_occupant { 9999 } else { 0 };
            (
                DrawbridgeState::Closed,
                DrawbridgeTransition::Raised { crushed_damage },
            )
        }
        DrawbridgeState::Destroyed => (
            DrawbridgeState::Destroyed,
            DrawbridgeTransition::DestroyedAndFellInMoat,
        ),
    }
}

/// Shatters drawbridge (e.g., via Wand of Striking or destruction effect), collapsing it into the moat.
pub fn destroy_drawbridge() -> (DrawbridgeState, DrawbridgeTransition) {
    (
        DrawbridgeState::Destroyed,
        DrawbridgeTransition::DestroyedAndFellInMoat,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_drawbridge_lowered_is_open() {
        let (state, trans) = toggle_drawbridge(DrawbridgeState::Closed, false);
        assert_eq!(state, DrawbridgeState::Open);
        assert_eq!(trans, DrawbridgeTransition::Lowered);
    }

    #[test]
    fn test_drawbridge_raised_with_occupant_crushes() {
        let (state, trans) = toggle_drawbridge(DrawbridgeState::Open, true);
        assert_eq!(state, DrawbridgeState::Closed);
        assert_eq!(
            trans,
            DrawbridgeTransition::Raised {
                crushed_damage: 9999
            }
        );
    }

    #[test]
    fn test_drawbridge_raised_empty_no_damage() {
        let (state, trans) = toggle_drawbridge(DrawbridgeState::Open, false);
        assert_eq!(state, DrawbridgeState::Closed);
        assert_eq!(trans, DrawbridgeTransition::Raised { crushed_damage: 0 });
    }
}

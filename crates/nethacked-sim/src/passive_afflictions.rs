//! Current Rust raw affliction phase; scheduling is owned by its caller.
//! The legacy owner runtime's: the game counts these down in
//! `nh_timeout_props` (props/timeout.rs).
#![cfg(feature = "owner-runtime")]
use crate::GameEvent;
use nethacked_core::afflictions::{tick_state, AfflictionTickResult};
use nethacked_types::AfflictionState;
pub(crate) fn recovery(
    state: &mut AfflictionState,
) -> (AfflictionTickResult, bool, Vec<GameEvent>) {
    recovery_with(state, "You wake up.", Some("You can see again."))
}
/// The recovery phase with `wake` as the line at the end of helplessness
/// and `sight` as the one when the timed blindness runs out.
pub(crate) fn recovery_with(
    state: &mut AfflictionState,
    wake: &str,
    sight: Option<&str>,
) -> (AfflictionTickResult, bool, Vec<GameEvent>) {
    let before = state.transient.clone();
    let result = tick_state(state);
    let t = &state.transient;
    let cleared = before.blinded > 0 && t.blinded == 0;
    let mut events = Vec::new();
    for (emit, text) in [
        (
            before.stunned > 0 && t.stunned == 0,
            "You feel a bit steadier now.",
        ),
        (
            before.confused > 0 && t.confused == 0,
            "You feel less confused now.",
        ),
        (cleared && sight.is_some(), sight.unwrap_or_default()),
        (before.helpless > 0 && t.helpless == 0, wake),
    ] {
        if emit {
            events.push(GameEvent::LogMessage { text: text.into() });
        }
    }
    (result, cleared, events)
}

//! M5a W1: where a monster may go, against C's traces and C's lines that no
//! trace reaches.

#[path = "support/replay.rs"]
mod replay;

use replay::{odd_squares, replay_all, rock, unknown_traps};

#[test]
fn every_mfndpos_of_the_traces() {
    let r = replay_all("mfndpos", |name, t, d| {
        let odd = odd_squares(d)?;
        if name == "walk-unseen" {
            return Some("the loader skips the hero's properties");
        }
        if odd.is_subset(&rock(t)) {
            return Some("W_NONDIGGABLE, W_NONPASSWALL (M6)");
        }
        odd.is_subset(&unknown_traps(t))
            .then_some("a trap type the engine does not have (M6)")
    });
    assert_eq!(r.calls, 1934);
}

#[test]
fn every_onscary_of_the_traces() {
    let r = replay_all("onscary", |_, _, _| None);
    assert_eq!((r.calls, r.agreed), (17952, 17952));
}

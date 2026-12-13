//! W2: the step of a monster (C monmove.c `m_move`, `set_apparxy` and what
//! they ask), against the recorded C calls and, for the lines no trace
//! reaches, by the C source.
#![cfg(feature = "oracle")]

#[path = "support/replay_traces.rs"]
mod replay;

use replay::replay_all;

#[test]
fn every_set_apparxy_of_the_traces() {
    let all = replay_all("set_apparxy", |_, _, _| None);
    assert_eq!(all.calls, 5414);
}

#[test]
fn every_m_move_of_the_traces() {
    let all = replay_all("m_move", |_, _, _| None);
    assert_eq!(all.calls, 2942);
}

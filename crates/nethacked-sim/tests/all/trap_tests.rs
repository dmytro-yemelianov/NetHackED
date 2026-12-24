//! M6a T1: the traps that shoot, squeak, close, put to sleep, rust, burn and
//! do magic (C trap.c), against C's traces and C's lines.

use nethacked_sim::oracle::{self, replay_turns};

/// The traces of T1's traps, sprung by the hero and by monsters.
const TRACES: [&str; 25] = [
    "trap-anti-magic-hero",
    "trap-anti-magic-mon",
    "trap-arrow-hero",
    "trap-arrow-mon",
    "trap-bear-hero",
    "trap-bear-mon",
    "trap-dart-hero",
    "trap-dart-mon",
    "trap-fire-hero",
    "trap-fire-mon",
    "trap-magic-hero",
    "trap-magic-mon",
    "trap-polymorph-hero",
    "trap-polymorph-mon",
    "trap-rocktrap-hero",
    "trap-rocktrap-mon",
    "trap-rust-hero",
    "trap-rust-mon",
    "trap-slp-gas-hero",
    "trap-slp-gas-mon",
    "trap-sqky-board-hero",
    "trap-sqky-board-mon",
    "trap-mon-knows",
    "trap-mon-unseen",
    "trap-seen-escape",
];

// C: trap.c dotrap, mintrap, trapeffect_*
#[test]
fn the_traces_of_the_traps() {
    for name in TRACES {
        let r = replay_turns(&oracle::load(name));
        assert!(r.stopped.is_none(), "{name}: {:?}", r.stopped);
        assert!(r.difference.is_none(), "{name}: {:?}", r.difference);
        assert_eq!(r.agreed, r.commands, "{name}");
    }
}

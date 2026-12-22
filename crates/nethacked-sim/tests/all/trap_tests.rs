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

/// C's makemon returns at once on a level whose `rndmongen` is off
/// (makemon.c:1168), and the engine's levels have no such flag.
const NO_RNDMONGEN: &str = "a level without random monsters, rndmongen (M6c)";

/// Where a replay ends: the trace, its command, a word of the difference and
/// what owns it.
const STOPS: [(&str, usize, &str, &str); 6] = [
    ("trap-arrow-mon", 3, "makemon", NO_RNDMONGEN),
    ("trap-bear-mon", 0, "makemon", NO_RNDMONGEN),
    ("trap-dart-mon", 2, "makemon", NO_RNDMONGEN),
    ("trap-mon-unseen", 2, "makemon", NO_RNDMONGEN),
    // she pulls at the jaws
    ("trap-bear-hero", 1, "trapmove", "T2's trapmove"),
    ("trap-polymorph-hero", 0, "polyself", "polyself (M7)"),
];

// C: trap.c dotrap, mintrap, trapeffect_*
#[test]
fn the_traces_of_the_traps() {
    let mut stops = 0;
    for name in TRACES {
        let r = replay_turns(&oracle::load(name));
        assert!(r.stopped.is_none(), "{name}: {:?}", r.stopped);
        let Some(d) = &r.difference else {
            assert_eq!(r.agreed, r.commands, "{name}");
            continue;
        };
        let stop = STOPS.iter().find(|s| s.0 == name && s.1 == d.command);
        assert!(stop.is_some_and(|s| d.text.contains(s.2)), "{name}: {d:?}");
        stops += 1;
    }
    assert_eq!(stops, STOPS.len(), "a stop that is no more");
}

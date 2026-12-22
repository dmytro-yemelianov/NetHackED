//! Fountains and sinks (fountain.c; `dodip` of potion.c, `polymorph_sink` of
//! do.c, `dosinkfall` of hack.c): the traces of C, and what no trace reaches.

use nethacked_sim::oracle::{self, replay_turns};

/// The traces that agree to their end; "dig-fountain" is in `dig_tests`.
const AGREE: [&str; 8] = [
    "fountain-dip",
    "fountain-dip-potion",
    "fountain-drink-1",
    "fountain-drink-2",
    "fountain-drink-4",
    "fountain-drink-5",
    "fountain-levitate",
    "sink-drink-3",
];

/// A trace that stops: the commands that agree, a word of the difference, its owner.
type Stop = (&'static str, usize, &'static str, &'static str);

/// `kick_nondoor` (dokick.c) is on no card of M6a.
const KICK: &str = "M7: kick_nondoor";
const STOPS: [Stop; 7] = [
    ("fountain-kick", 0, "kick_nondoor dokick.c:1085", KICK),
    ("sink-kick", 0, "kick_nondoor dokick.c:1201", KICK),
    ("sink-dip", 0, "exercise attrib.c:509", "M7: potionbreathe"),
    ("sink-drink-1", 0, "C made 2 draws", "M7: vomit"),
    ("sink-drink-2", 2, "polyself polyself.c:490", "M7: polyself"),
    ("sink-ring", 0, "dosinkring do.c:649", "M7: dosinkring"),
    ("sink-wash", 0, "yn -", "M7: dip_ok, her hands"),
];

#[test]
fn the_traces_of_fountains_and_sinks() {
    let mut bad = Vec::new();
    let all = AGREE.iter().map(|n| (*n, None));
    for (name, stop) in all.chain(STOPS.iter().map(|s| (s.0, Some(s)))) {
        let r = replay_turns(&oracle::load(name));
        let end = (r.difference.as_ref().map(|d| d.text.clone())).or(r.stopped.clone());
        let good = match (stop, &end) {
            (None, None) => r.agreed == r.played,
            (Some(s), Some(text)) => r.agreed == s.1 && text.contains(s.2),
            _ => false,
        };
        if !good {
            let owner = stop.map_or("whole", |s| s.3);
            bad.push(format!("{name} ({owner}): {} agreed, {end:?}", r.agreed));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

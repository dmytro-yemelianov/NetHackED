//! M5c L1, L2: the levels of C's `mklev` from the seeds of the level traces.

#[path = "support/isaac64.rs"]
mod isaac64;

use std::collections::HashSet;

use isaac64::Isaac64;
use nethacked_dungeon::DungeonLevel;
use nethacked_sim::oracle::{self, Loader, TraceEvent};
use nethacked_sim::SimulationWorld;
use nethacked_types::Tile;

const TRACES: [&str; 6] = [
    "level-door-01",
    "level-door-02",
    "level-door-03",
    "level-plain-01",
    "level-plain-02",
    "level-plain-03",
];

/// C's `VAULT` room type.
const VAULT: i8 = 4;

/// The oracle kit's seeds (rnglog.patch, `sys_random_seed`): a splitmix64 stream from the
/// trace's seed, one number per `init_random` and `reseed_random`.
fn splitmix(seed: u64) -> impl Iterator<Item = u64> {
    let mut state = seed;
    std::iter::repeat_with(move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    })
}

/// The core draws of the `n`th `mklev` of the trace: the game seeds the core and display RNGs
/// once, and `mklev` reseeds both as it starts and as it ends.
fn mklev_draws(seed: u64, n: usize) -> Vec<u64> {
    let core = splitmix(seed).nth(2 + 4 * n).unwrap();
    let mut g = Isaac64::new(core);
    (0..40_000).map(|_| g.next_u64()).collect()
}

/// The trace's seed, from its header.
fn seed_of(name: &str) -> u64 {
    let path = format!(
        "{}/../../tests/oracle/traces/{name}.trace",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).unwrap();
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix("# seed: "))
        .unwrap();
    line.trim().parse().unwrap()
}

/// Each level the trace dumps, as the loader reads it.
fn c_levels(name: &str) -> Vec<SimulationWorld> {
    let t = oracle::load(name);
    let mut l = Loader::new(&t);
    let (mut out, mut fresh) = (Vec::new(), false);
    for e in &t.events {
        let begins = matches!(e, TraceEvent::State { tag, text } if tag == "level" && text.starts_with("begin"));
        fresh |= begins;
        let state = matches!(e, TraceEvent::State { .. });
        l.apply_event(e);
        if !state && fresh {
            out.push(l.world.clone());
            fresh = false;
        }
    }
    if fresh {
        l.end_group();
        out.push(l.world);
    }
    out
}

/// C's level `c` made again: its world, a level of stone, and the draws of `mklev`.
fn bare(c: &SimulationWorld, draws: Vec<u64>) -> SimulationWorld {
    let mut w = c.clone();
    w.level = DungeonLevel::new_solid(Tile::Stone);
    w.attach_raw(draws);
    w
}

/// The rooms but the vault, by their place: C's `qsort` orders rooms of one `lx` as the C
/// library does, the port as they were made.
fn room_lines(w: &SimulationWorld) -> Vec<String> {
    let rooms = w.level.rooms.iter().filter(|r| r.rtype != VAULT);
    let line = |r: &nethacked_dungeon::Room| {
        let (lx, hx, ly, hy) = (r.x1 + 1, r.x2 - 1, r.y1 + 1, r.y2 - 1);
        format!("lx={lx:02} hx={hx} ly={ly:02} hy={hy} rlit={}", r.rlit)
    };
    let mut lines: Vec<String> = rooms.map(line).collect();
    lines.sort();
    lines
}

/// L1: `makerooms` then `sort_rooms` puts the rooms where C's `mklev` does, lit as C's are,
/// on every level of the six traces (C's `getbones` and `makelevel` draw once each first).
#[test]
fn the_rooms_of_each_trace_level_are_c_rooms() {
    for name in TRACES {
        for (n, c) in c_levels(name).iter().enumerate() {
            let mut w = bare(c, mklev_draws(seed_of(name), n).split_off(2));
            w.init_rect();
            w.makerooms(&HashSet::new());
            w.sort_rooms();
            assert_eq!(room_lines(&w), room_lines(c), "{name} level {}", c.depth);
        }
    }
}

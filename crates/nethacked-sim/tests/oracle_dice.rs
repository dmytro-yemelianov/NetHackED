//! The dice oracle: the spike's ISAAC64 port against the recorded C cases, and
//! the world's C-named draws against the port on the same raw stream.

#[path = "support/isaac64.rs"]
mod isaac64;

use isaac64::{d_with, rn2_with, rnd_with, rne_with, rnl_with, rnz_with, seeded, Isaac64};
use nethacked_sim::SimulationWorld;

/// The C wrapper's entry points (src/wrap.c) on the port.
fn wrapper(name: &str, a: &[i64]) -> Option<i64> {
    let i = |k: usize| a[k] as i32;
    let r = match name {
        "w_rn2" if i(1) > 0 => rn2_with(&mut seeded(i(0)), i(1)),
        "w_rnd" if i(1) > 0 => rnd_with(&mut seeded(i(0)), i(1)),
        "w_rnl" if i(2) > 0 => rnl_with(&mut seeded(i(0)), i(1) as i8 as i32, i(2)),
        "w_d" if (0..=1000).contains(&i(1)) && i(2) > 0 => d_with(&mut seeded(i(0)), i(1), i(2)),
        "w_rne" if i(2) > 0 => rne_with(&mut seeded(i(0)), i(1), i(2)),
        "w_rnz" => rnz_with(&mut seeded(i(0)), i(1), i(2)),
        "w_seq" if (0..=1000).contains(&i(1)) && i(2) > 0 => {
            let mut g = seeded(i(0));
            (0..=i(1))
                .map(|_| rn2_with(&mut g, i(2)))
                .last()
                .unwrap_or(0)
        }
        _ => return None,
    };
    Some(i64::from(r))
}

#[test]
fn isaac64_port_matches_recorded_c() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/oracle/dice/cases.jsonl"
    );
    let text = std::fs::read_to_string(path).expect("cases.jsonl");
    let mut checked = 0;
    for line in text.lines() {
        let v: serde_json::Value = serde_json::from_str(line).expect("case");
        let name = v["fn"].as_str().expect("fn");
        let args: Vec<i64> = v["args"]
            .as_array()
            .expect("args")
            .iter()
            .map(|x| x.as_i64().expect("int"))
            .collect();
        let want = v["ok"].as_i64().expect("ok");
        // Out of C's domain the wrapper returned 0: nothing to compare.
        if let Some(got) = wrapper(name, &args) {
            assert_eq!(got, want, "{name}{args:?}");
            checked += 1;
        }
    }
    assert!(checked > 500, "only {checked} in-domain cases");
}

fn world_with(seed: u64, luck: i32, level: u32) -> SimulationWorld {
    let mut g = Isaac64::new(seed);
    let raw: Vec<u64> = (0..4000).map(|_| g.next_u64()).collect();
    let mut w = SimulationWorld::new_with_seed(seed);
    w.attach_raw(raw);
    w.player_luck = luck;
    let pid = w.player_id;
    w.arena.actors.get_mut(pid).expect("hero").level = level;
    w
}

#[test]
fn world_draws_match_c_on_one_stream() {
    let mut compared = 0;
    for seed in 1..=50u64 {
        let mut w = world_with(seed, 0, 1);
        let mut g = Isaac64::new(seed);
        for x in [2, 15, 16, 20, 100] {
            assert_eq!(
                w.rn2(x as u32) as i32,
                rn2_with(&mut g, x),
                "rn2({x}) seed {seed}"
            );
            assert_eq!(
                w.rnd(x as u32) as i32,
                rnd_with(&mut g, x),
                "rnd({x}) seed {seed}"
            );
            assert_eq!(
                w.d(3, x as u32) as i32,
                d_with(&mut g, 3, x),
                "d(3,{x}) seed {seed}"
            );
            compared += 3;
        }
        for luck in -13..=13 {
            w.player_luck = luck;
            for x in [2, 15, 16, 20, 100] {
                assert_eq!(
                    w.rnl(x as u32) as i32,
                    rnl_with(&mut g, luck, x),
                    "rnl({x}) luck {luck} seed {seed}"
                );
                compared += 1;
            }
        }
        for level in [1u32, 14, 15, 30] {
            let pid = w.player_id;
            w.arena.actors.get_mut(pid).expect("hero").level = level;
            for x in [1, 2, 4, 7] {
                assert_eq!(
                    w.rne(x) as i32,
                    rne_with(&mut g, level as i32, x as i32),
                    "rne({x}) level {level} seed {seed}"
                );
                compared += 1;
            }
            for i in [-300, 0, 1, 50, 1000] {
                assert_eq!(
                    w.rnz(i),
                    rnz_with(&mut g, level as i32, i),
                    "rnz({i}) level {level} seed {seed}"
                );
                compared += 1;
            }
        }
        // Both used the same number of raw draws: the next one agrees.
        assert_eq!(
            w.rn2(1_000_003) as u64,
            g.next_u64() % 1_000_003,
            "stream position, seed {seed}"
        );
    }
    assert!(compared > 9_000);
}

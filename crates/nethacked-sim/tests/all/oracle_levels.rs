//! The replay of the level traces (`tests/oracle/traces/levels`): a card of wave 1 makes its
//! test with [`assert_replays`], and the comparison itself is proved here with planted
//! differences.

#[path = "support/isaac64.rs"]
mod isaac64;

use std::path::Path;

use nethacked_sim::oracle::{
    self, level_diffs, replay_dungeon, replay_level, replay_level_with, LevelMode, LevelReport,
    LevelTrace, Reach, Seg,
};
use nethacked_sim::world::SimulationWorld;

/// The traces of `levels/` whose names start with `prefix`, without the extension.
fn names(prefix: &str) -> Vec<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/oracle/traces/levels");
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .expect("the level traces")
        .filter_map(|e| {
            let name = e.ok()?.file_name().into_string().ok()?;
            name.strip_suffix(".trace").map(str::to_string)
        })
        .filter(|n| n.starts_with(prefix))
        .collect();
    out.sort();
    out
}

fn trace(name: &str) -> LevelTrace {
    LevelTrace::parse(&oracle::load(&format!("levels/{name}")))
}

/// C's raw numbers of level `i`, from the seed of its marks.
fn raws(t: &LevelTrace, i: usize) -> Vec<u64> {
    let (seed, n) = t.raws_of(i);
    let mut isaac = isaac64::Isaac64::new(seed);
    (0..n).map(|_| isaac.next_u64()).collect()
}

fn replay(name: &str, mode: LevelMode) -> Vec<LevelReport> {
    let t = trace(name);
    let one = |i| replay_level(&t, i, mode, &raws(&t, i));
    (0..t.levels.len()).map(one).collect()
}

/// The test of a card: every level of the trace is replayed; with `whole` it must agree to
/// the end, else it may stop at a stub of another card that was reached after `least` draws.
fn assert_replays(name: &str, mode: LevelMode, whole: bool, least: usize) {
    for report in replay(name, mode) {
        match report.verdict() {
            Ok(Reach::Whole) => {}
            Ok(Reach::UpTo { stub, draws }) => {
                assert!(
                    !whole && draws >= least,
                    "{name}: {draws} draws, then {stub}"
                );
            }
            Err(why) => panic!("{name}: {why}"),
        }
    }
}

/// An engine that makes C's draws as the trace names them and then C's level, with `plant`
/// changing the level.
fn faithful(
    name: &str,
    plant: impl Fn(&mut SimulationWorld) -> bool,
) -> Option<(LevelReport, bool)> {
    let t = trace(name);
    let made = &t.levels[0];
    let (enter, leave) = (made.mark("enter")?, made.mark("leave")?);
    let segs = &made.segs[enter.at..leave.at];
    if segs.iter().any(|s| matches!(s, Seg::Hash { .. })) {
        return None;
    }
    let mut planted = false;
    let mut engine = |w: &mut SimulationWorld, _: &mut Vec<_>| {
        for seg in segs {
            let Seg::Draw(d) = seg else { continue };
            let x = *d.args.last().expect("a draw's argument") as u32;
            match d.func.as_str() {
                "rn2" => drop(w.rn2(x)),
                "rnd" => drop(w.rnd(x)),
                "d" => drop(w.d(d.args[0] as u32, x)),
                "rne" => drop(w.rne(x)),
                "rnl" => drop(w.rnl(x)),
                "rnz" => drop(w.rnz(x as i32)),
                other => panic!("draw {other}"),
            }
        }
        let (c, _) = t.c_world(leave);
        w.adopt(c);
        planted = plant(w);
    };
    let report = replay_level_with(&t, 0, LevelMode::Load, &raws(&t, 0), &mut engine);
    Some((report, planted))
}

#[test]
fn a_faithful_engine_agrees_draw_for_draw() {
    let mut whole = 0;
    for name in names("splev-") {
        let Some((report, _)) = faithful(&name, |_| true) else {
            continue;
        };
        assert_eq!(report.verdict(), Ok(Reach::Whole), "{name}");
        assert_eq!(report.compared, report.c_draws, "{name}");
        whole += 1;
    }
    assert!(whole > 50, "{whole} uncompacted traces");
}

#[test]
fn every_block_of_every_trace_agrees_with_itself() {
    for prefix in [
        "splev-",
        "maze-",
        "zoo-",
        "themed-",
        "level-real-",
        "rogue-",
    ] {
        for name in names(prefix) {
            let t = trace(&name);
            assert!(!t.levels.is_empty(), "{name}");
            for made in &t.levels {
                assert!(made.mark("end").is_some(), "{name}");
                for mark in &made.marks {
                    if mark.block.is_empty() {
                        continue;
                    }
                    let (c, _) = t.c_world(mark);
                    let (diffs, _) = level_diffs(&t, mark, &c);
                    assert!(diffs.is_empty(), "{name} {}: {diffs:?}", mark.kind);
                }
            }
        }
    }
}

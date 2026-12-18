//! Replays a C function of a card over every trace that calls it.
#![allow(dead_code)] // each test file uses its part

use std::collections::{BTreeMap, BTreeSet};

use nethacked_sim::oracle::{self, replay_calls, stub_call, CallArgs, CallOutcome, CallReport};
use nethacked_sim::SimulationWorld;

/// What the replay of one function over many traces gave.
#[derive(Debug, Default)]
pub struct Replayed {
    pub calls: usize,
    pub agreed: usize,
    /// The calls that differed though they entered no stub: `trace: difference`.
    pub differed: Vec<String>,
    /// The calls that differed and entered a stub: per stub, how many.
    pub held_back: BTreeMap<String, usize>,
}

impl Replayed {
    /// At least one call was replayed, and each agreed or entered one of
    /// `stubs`, which other lanes fill.
    pub fn agrees_but_for(&self, stubs: &[&str]) {
        assert!(self.calls > 0, "nothing was replayed");
        assert_eq!(self.differed, Vec::<String>::new());
        let held: Vec<&String> = self.held_back.keys().collect();
        let known = held.iter().all(|s| stubs.contains(&s.as_str()));
        assert!(known, "{held:?} not in {stubs:?}");
    }
}

/// Replays `function` over `traces`, with a line per trace on stdout.
pub fn replay(function: &str, traces: &[&str]) -> Replayed {
    replay_with(function, traces, stub_call(function))
}

/// [`replay`] with `call` for the Rust side of `function`.
pub fn replay_with(
    function: &str,
    traces: &[&str],
    call: fn(&mut SimulationWorld, &CallArgs) -> CallOutcome,
) -> Replayed {
    let mut all = Replayed::default();
    for trace in traces {
        let t = oracle::load(trace);
        let r: CallReport = replay_calls(&t, function, call);
        assert!(r.calls > 0, "{function} is not called in {trace}");
        println!("{trace}: {} calls, {} agreed", r.calls, r.agreed);
        all.calls += r.calls;
        all.agreed += r.agreed;
        let mut seen = BTreeSet::new();
        let held = r.entered.values().flatten();
        for d in r.differed.iter().chain(held) {
            if !seen.insert(d.call) {
                continue; // it entered more stubs than one
            }
            println!("  call {} {:?}: {:?}", d.call, d.entered, d.diffs);
            if d.entered.is_empty() {
                all.differed.push(format!("{trace}: {d:?}"));
            }
            let stubs: BTreeSet<&String> = d.entered.iter().collect();
            for stub in stubs {
                *all.held_back.entry(stub.clone()).or_default() += 1;
            }
        }
    }
    println!(
        "{function}: {} calls, {} agreed, {} differed, held back {:?}",
        all.calls,
        all.agreed,
        all.differed.len(),
        all.held_back
    );
    all
}

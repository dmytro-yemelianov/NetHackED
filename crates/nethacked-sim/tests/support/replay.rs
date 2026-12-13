//! Replays a C function of a card over every trace that calls it.
#![allow(dead_code)] // each test file uses its part

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use nethacked_sim::oracle::{
    self, replay_calls, stub_call, CallArgs, CallDiff, CallOutcome, CallReport, DiffKind,
};
use nethacked_sim::SimulationWorld;

/// What the replay of one function over many traces gave.
#[derive(Debug, Default)]
pub struct Replayed {
    pub calls: usize,
    pub agreed: usize,
    /// The calls that differ in the look of a shuffled kind and in nothing
    /// else ([`only_a_shuffled_look`]).
    pub shuffled: usize,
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

/// The exception of M5a: a trace does not say how C shuffled the looks, so a
/// line that names a kind by its look ("an opera cloak" for "a tattered cape")
/// cannot agree. Card O6 records the looks: delete this function then, with
/// [`shuffled_looks`] and `shuffled`.
fn only_a_shuffled_look(d: &CallDiff) -> bool {
    let mut looks = shuffled_looks().clone();
    looks.sort_by_key(|l| std::cmp::Reverse(l.len()));
    let blur = |line: &str| {
        looks.iter().fold(line.to_owned(), |line, look| {
            let an = line.replace(&format!("an {look}"), "a look");
            let a = an.replace(&format!("a {look}"), "a look");
            a.replace(look, "look")
        })
    };
    d.diffs.iter().all(|diff| {
        let (c, rust) = diff.text.split_once(", Rust ").unwrap_or_default();
        let c = c.strip_prefix("C ").unwrap_or_default();
        diff.kind == DiffKind::Message && !c.is_empty() && blur(c) == blur(rust)
    })
}

/// The looks that a kind has in one game and another kind in the next.
fn shuffled_looks() -> &'static Vec<&'static str> {
    static LOOKS: OnceLock<Vec<&str>> = OnceLock::new();
    LOOKS.get_or_init(|| {
        let mut looks = BTreeSet::new();
        for seed in 0..4 {
            let w = SimulationWorld::new_with_seed(seed);
            let moved = w
                .objects
                .indices()
                .filter(|idx| w.objects.row(*idx).descr_idx != *idx);
            looks.extend(moved.filter_map(|idx| w.oc_descr_at(idx)));
        }
        looks.into_iter().collect()
    })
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
            if only_a_shuffled_look(d) {
                all.shuffled += 1;
                continue;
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
        "{function}: {} calls, {} agreed, {} a shuffled look, {} differed, held back {:?}",
        all.calls,
        all.agreed,
        all.shuffled,
        all.differed.len(),
        all.held_back
    );
    all
}

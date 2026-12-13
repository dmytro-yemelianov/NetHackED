//! Replays a C function of a card over every trace that calls it.

use nethacked_sim::oracle::{self, replay_calls, stub_call, CallReport};

/// What the replay of one function over many traces gave.
#[derive(Debug, Default)]
pub struct Replayed {
    pub calls: usize,
    pub agreed: usize,
    /// The calls that differed though they entered no stub: `trace: difference`.
    pub differed: Vec<String>,
    /// The calls that differed and entered a stub: per stub, how many.
    pub held_back: std::collections::BTreeMap<String, usize>,
}

/// Replays `function` over `traces`, with a line per trace on stdout.
pub fn replay(function: &str, traces: &[&str]) -> Replayed {
    let mut all = Replayed::default();
    for trace in traces {
        let t = oracle::load(trace);
        let r: CallReport = replay_calls(&t, function, stub_call(function));
        println!("{trace}\n{}", r.summary());
        assert!(r.calls > 0, "{function} is not called in {trace}");
        all.calls += r.calls;
        all.agreed += r.agreed;
        for d in &r.differed {
            all.differed.push(format!("{trace}: {d:?}"));
        }
        for (stub, calls) in &r.entered {
            *all.held_back.entry(stub.clone()).or_default() += calls.len();
            for d in calls {
                println!("  {trace} {stub} call {}: {:?}", d.call, d.diffs);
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

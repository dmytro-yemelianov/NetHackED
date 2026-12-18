//! Replays every call of a function in every trace of `tests/oracle/traces`.
#![allow(dead_code)] // each test file uses a part of it

use std::collections::{BTreeMap, BTreeSet};

use nethacked_sim::oracle::{self, replay_calls, stub_call, CallDiff, CallReport, DiffKind};
use nethacked_sim::oracle::{StateLine, Trace, TraceEvent};

/// What the traces say of one function.
#[derive(Debug, Default)]
pub struct Replayed {
    pub calls: usize,
    pub agreed: usize,
    /// The calls each stub of another lane holds back.
    pub entered: BTreeMap<String, usize>,
    /// The calls that differ for a reason the engine's terrain or the loader
    /// gives (see [`excuse`]), by reason.
    pub excused: BTreeMap<&'static str, usize>,
}

/// Every trace that has a call of `function`.
pub fn traces_of(function: &str) -> Vec<(String, Trace)> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle/traces");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("the traces")
        .filter_map(|e| {
            let name = e.ok()?.file_name();
            name.to_str()?.strip_suffix(".trace").map(str::to_owned)
        })
        .collect();
    names.sort();
    let call = format!("call {function} ");
    names
        .into_iter()
        .filter(|n| {
            let text = std::fs::read_to_string(format!("{dir}/{n}.trace"));
            text.expect("a trace").contains(&call)
        })
        .map(|n| (n.clone(), oracle::load(&n)))
        .collect()
}

/// Replays every call of `function` in every trace; fails on a call that
/// differs without a stub or an excuse.
pub fn replay_all(
    function: &str,
    excuse: impl Fn(&str, &Trace, &CallDiff) -> Option<&'static str>,
) -> Replayed {
    let (mut all, mut bad) = (Replayed::default(), Vec::new());
    for (name, t) in traces_of(function) {
        let r: CallReport = replay_calls(&t, function, stub_call(function));
        all.calls += r.calls;
        all.agreed += r.agreed;
        for (stub, calls) in &r.entered {
            *all.entered.entry(stub.clone()).or_default() += calls.len();
        }
        let mut odd = 0;
        for d in &r.differed {
            match excuse(&name, &t, d) {
                Some(why) => *all.excused.entry(why).or_default() += 1,
                None => {
                    if odd == 0 {
                        bad.push(format!("{name}: call {}: {:?}", d.call, d.diffs));
                    }
                    odd += 1;
                }
            }
        }
        if odd > 1 {
            bad.push(format!("{name}: {odd} such calls"));
        }
    }
    println!("{function}: {all:?}");
    assert!(bad.is_empty(), "{function}:\n{}", bad.join("\n"));
    all
}

/// The squares of `C [(x, y, info), ...], Rust [...]`.
fn squares(text: &str) -> BTreeSet<(i64, i64, i64)> {
    let mut out = BTreeSet::new();
    for part in text.split('(').skip(1) {
        let triple = part.split(')').next().unwrap_or("");
        let n: Vec<i64> = triple.split(", ").filter_map(|s| s.parse().ok()).collect();
        if let [x, y, info] = n[..] {
            out.insert((x, y, info));
        }
    }
    out
}

/// The squares where the lists of C and Rust are not the same; `None` when
/// the call differs in something else.
pub fn odd_squares(d: &CallDiff) -> Option<BTreeSet<(i64, i64)>> {
    let only = |k: &DiffKind| matches!(k, DiffKind::Return | DiffKind::Poss);
    if !d.diffs.iter().all(|x| only(&x.kind)) {
        return None;
    }
    let poss = d.diffs.iter().find(|x| x.kind == DiffKind::Poss)?;
    let (c, rust) = poss.text.split_once("Rust")?;
    let (c, rust) = (squares(c), squares(rust));
    Some(c.symmetric_difference(&rust).map(|s| (s.0, s.1)).collect())
}

/// C `W_NONDIGGABLE` (rm.h:301).
const W_NONDIGGABLE: u32 = 0x08;

/// Squares of rock that nobody digs: stone or a wall (or a tree) that the
/// trace's `flags` plane marks `W_NONDIGGABLE` (`may_dig`, hack.c:923), which
/// the engine's `Tile` does not hold (M6). Rock that can be dug is not here.
pub fn rock(t: &Trace) -> BTreeSet<(i64, i64)> {
    let start = t.events.iter().position(|e| {
        matches!(e, TraceEvent::State { tag, text } if tag == "level" && text.starts_with("begin"))
    });
    let rows = t.events[start.expect("a level block")..]
        .iter()
        .filter_map(|e| match e {
            TraceEvent::State { tag, text } if tag == "level" && text.starts_with("row ") => {
                Some(StateLine::parse(tag, text).expect("a level row"))
            }
            _ => None,
        });
    let mut out = BTreeSet::new();
    for line in rows.take(nethacked_types::ROWNO) {
        let y = line.word_int(1).expect("the row");
        let plane = |k: &str| {
            let text = line
                .fields
                .get(k)
                .and_then(|v| v.as_str())
                .expect("a plane");
            oracle::plane(text, 2).expect("a plane")
        };
        let (typ, flags) = (plane("typ"), plane("flags"));
        for x in 1..nethacked_types::COLNO {
            // IS_STWALL or TREE (the plane holds typ + 128)
            let rock = typ[x] <= 128 + 13;
            if rock && flags[x] & W_NONDIGGABLE != 0 {
                out.insert((x as i64, y));
            }
        }
    }
    out
}

/// Squares with a trap of a type that the engine's `TrapType` does not have:
/// the loader does not place it.
pub fn unknown_traps(t: &Trace) -> BTreeSet<(i64, i64)> {
    const KNOWN: [i64; 13] = [1, 2, 3, 8, 9, 10, 11, 12, 15, 16, 18, 21, 22];
    let mut out = BTreeSet::new();
    for e in &t.events {
        let TraceEvent::State { tag, text } = e else {
            continue;
        };
        if tag != "sq" {
            continue;
        }
        let line = StateLine::parse(tag, text).expect("an sq line");
        let ttyp = line.fields.get("trap").and_then(|t| t.get("ttyp"));
        if ttyp
            .and_then(|n| n.as_i64())
            .is_some_and(|n| !KNOWN.contains(&n))
        {
            let at = |i| line.word_int(i).expect("a coordinate");
            out.insert((at(0), at(1)));
        }
    }
    out
}

/// The number `key` of the hero's lines before the event `at`.
pub fn hero_field(t: &Trace, at: usize, key: &str) -> i64 {
    let before = t.events[..at].iter().rev();
    let mut values = before.filter_map(|e| match e {
        TraceEvent::State { tag, text } if tag == "hero" => {
            let line = StateLine::parse(tag, text).expect("a hero line");
            line.fields.get(key)?.as_i64()
        }
        _ => None,
    });
    values.next().unwrap_or(0)
}

/// Whether clouds of gas hang over the level at the event `at`.
pub fn gas(t: &Trace, at: usize) -> bool {
    let mut clouds = BTreeSet::new();
    for e in &t.events[..at] {
        let TraceEvent::State { tag, text } = e else {
            continue;
        };
        if tag != "sq" || !text.contains("region=") {
            continue;
        }
        let line = StateLine::parse(tag, text).expect("an sq line");
        let at = (line.word_int(0), line.word_int(1));
        if line
            .fields
            .get("region")
            .is_some_and(|r| r.as_object().is_some_and(|o| !o.is_empty()))
        {
            clouds.insert(format!("{at:?}"));
        } else {
            clouds.remove(&format!("{at:?}"));
        }
    }
    !clouds.is_empty()
}

/// Why the `mfndpos` call `d` of `t` may differ: what the engine's terrain
/// does not hold.
pub fn terrain(t: &Trace, d: &CallDiff) -> Option<&'static str> {
    let odd = odd_squares(d)?;
    if odd.is_subset(&rock(t)) {
        return Some("W_NONDIGGABLE, walls nobody digs (M6)");
    }
    odd.is_subset(&unknown_traps(t))
        .then_some("a trap type the engine does not have (M6)")
}

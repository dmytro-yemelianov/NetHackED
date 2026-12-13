//! M5a C1: making a monster (C makemon.c `makemon`), by the oracle's calls and
//! by the sheet.

use std::collections::BTreeMap;

use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::oracle::{self, replay_calls, CallOutcome, CallRet, Draw, Trace, TraceEvent};
use nethacked_sim::GameEvent;

// ---- all that the replay of `makemon` leaves out ----

/// The C functions whose draws are another card's: C3's belongings, D2's new
/// shape, and the tail of a long worm (worm.c, M5b).
const OTHERS: [&str; 14] = [
    "rnd_nextto_goodpos",
    "m_initweap",
    "m_initthrow",
    "m_initinv",
    "rnd_offensive_item",
    "rnd_defensive_item",
    "rnd_misc_item",
    "mksobj_init",
    "blessorcurse",
    "rnd_class",
    "select_newcham_form",
    "mgender_from_permonst",
    "pickvampshape",
    "pick_nasty",
];

// ---- nothing else ----

/// The C function that made the draw.
fn caller(d: &Draw) -> &str {
    d.site.split(' ').next().unwrap_or_default()
}

/// The draws of the call whose `call` line is event `at`.
fn draws_of(t: &Trace, at: usize) -> Vec<Draw> {
    let mut depth = 0;
    let mut draws = Vec::new();
    for e in &t.events[at..] {
        match e {
            TraceEvent::State { tag, .. } if tag == "call" => depth += 1,
            TraceEvent::State { tag, .. } if tag == "ret" => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            TraceEvent::Rng(d) => draws.push(d.clone()),
            _ => {}
        }
    }
    draws
}

/// The line shown last before each call of `makemon`, in order (C
/// `gp.prevmsg`, which `Norep` asks).
fn lines_before(t: &Trace) -> Vec<Option<String>> {
    let (mut last, mut before, mut depth) = (None, Vec::new(), 0);
    for e in &t.events {
        match e {
            TraceEvent::Msg(line) => last = Some(line.clone()),
            TraceEvent::State { tag, text } if tag == "call" => {
                if depth == 0 && text.starts_with("makemon ") {
                    before.push(last.clone());
                }
                depth += 1;
            }
            TraceEvent::State { tag, .. } if tag == "ret" => depth -= 1,
            _ => {}
        }
    }
    before
}

/// What the replay of a trace's calls of `makemon` gave: how many agree whole,
/// and how many up to the first draw of another card, by the card's function.
#[derive(Debug, Default, PartialEq, Eq)]
struct Replayed {
    calls: usize,
    whole: usize,
    until: BTreeMap<String, usize>,
    /// The calls that are neither.
    wrong: Vec<String>,
}

fn replayed(name: &str) -> Replayed {
    let t = oracle::load(name);
    let before = lines_before(&t);
    let mut nth = 0;
    let r = replay_calls(&t, "makemon", |w, a| {
        let mut events = Vec::new();
        if let Some(text) = before[nth].clone() {
            w.event_log.push(GameEvent::LogMessage { text });
        }
        nth += 1;
        w.vision_recalc(); // the loader leaves the view to its first reader
        let species = a.mndx(w, "ptr");
        let at = (a.int("x") != 0 || a.int("y") != 0).then(|| a.at());
        let flags = MmFlags(a.int("mmflags") as u32);
        let mon = w.makemon(species, at, flags, &mut events);
        CallOutcome::new(CallRet::Mon(mon), events)
    });
    let mut out = Replayed {
        calls: r.calls,
        whole: r.agreed,
        ..Replayed::default()
    };
    let entered = r.entered.values().flatten();
    let all: BTreeMap<usize, _> = r
        .differed
        .iter()
        .chain(entered)
        .map(|d| (d.call, d))
        .collect();
    for d in all.into_values() {
        let draws = draws_of(&t, d.event);
        let name_of = |n: usize| draws.get(n).map(caller);
        // S1: the engine's hero sees only eight squares far
        let unseen = d.entered.iter().any(|s| s == "cansee")
            && name_of(d.draws_agreed) == Some("makemon_rnd_goodpos");
        let other = draws.iter().position(|x| OTHERS.contains(&caller(x)));
        // an object's number comes before its other draws
        let other = other.map(|n| {
            if name_of(n - 1) == Some("next_ident") {
                n - 1
            } else {
                n
            }
        });
        match other {
            _ if unseen => *out.until.entry("cansee".into()).or_default() += 1,
            Some(n) if d.draws_agreed >= n => {
                let held = OTHERS.contains(&caller(&draws[n]));
                let by = name_of(n + usize::from(!held)).unwrap_or_default();
                *out.until.entry(by.to_owned()).or_default() += 1;
            }
            _ => out.wrong.push(format!("{name}: {d:?}")),
        }
    }
    out
}

// C: makemon.c makemon
#[test]
fn every_species_is_made_as_c_makes_it() {
    let r = replayed("makemon-all");
    println!("{} calls, {} whole, until {:?}", r.calls, r.whole, r.until);
    assert!(r.calls > 0);
    assert!(
        r.wrong.is_empty(),
        "{} wrong: {:#?}",
        r.wrong.len(),
        &r.wrong[..r.wrong.len().min(5)]
    );
}

// C: makemon.c makemon, makemon_rnd_goodpos, m_initgrp
#[test]
fn a_random_monster_comes_as_c_makes_it() {
    let r = replayed("makemon-random");
    println!("{} calls, {} whole, until {:?}", r.calls, r.whole, r.until);
    assert!(r.calls > 0);
    assert!(
        r.wrong.is_empty(),
        "{} wrong: {:#?}",
        r.wrong.len(),
        &r.wrong[..r.wrong.len().min(5)]
    );
}

//! M6c O1: the loader of the endgame traces' own lines, `level endgame` and
//! `level bubbles` (scripts/oracle/oraclestate.h orc_endgame). The world gets
//! them from oracle/endgame.rs; a test that compares a later line reads it here.

use nethacked_sim::oracle::{self, world_from_trace, StateLine, Trace, TraceEvent};

/// C: you.h u_event, decl.h svt.tune and svi.inv_pos
#[derive(Debug, PartialEq)]
pub struct Endgame {
    pub tune: String,
    pub uheard: i64,
    pub ascended: bool,
    /// C: u.ualignbase, current and original
    pub alignbase: (i64, i64),
    pub invpos: (i64, i64),
}

/// C: hack.h struct bubble: the corner, the drift, the size and one row mask a row.
#[derive(Debug, PartialEq)]
pub struct Bubble {
    pub at: (i64, i64),
    pub drift: (i64, i64),
    pub width: i64,
    pub rows: Vec<i64>,
}

/// C: svb.bbubbles in list order, and which way movebubbles walked it last.
#[derive(Debug, PartialEq)]
pub struct Bubbles {
    pub up: bool,
    pub list: Vec<Bubble>,
}

fn lines<'a>(t: &'a Trace, part: &'a str) -> impl Iterator<Item = StateLine> + 'a {
    t.events.iter().filter_map(move |e| match e {
        TraceEvent::State { tag, text } if tag == "level" && text.starts_with(part) => {
            Some(StateLine::parse(tag, text).expect("a level line"))
        }
        _ => None,
    })
}

/// The `level endgame` lines of a trace, in order.
pub fn endgame_of(t: &Trace) -> Vec<Endgame> {
    lines(t, "endgame ")
        .map(|l| {
            let n = |k: &str| l.fields[k].as_i64().expect("a number");
            // `a,b` is no JSON, so the loader reads it as text
            let pair = |k: &str| {
                let (a, b) = l.fields[k]
                    .as_str()
                    .expect("a pair")
                    .split_once(',')
                    .unwrap();
                (a.parse().unwrap(), b.parse().unwrap())
            };
            Endgame {
                tune: l.fields["tune"].as_str().unwrap_or_default().to_string(),
                uheard: n("uheard"),
                ascended: n("ascended") != 0,
                alignbase: pair("alignbase"),
                invpos: pair("invpos"),
            }
        })
        .collect()
}

/// The `level bubbles` lines of a trace, in order.
pub fn bubbles_of(t: &Trace) -> Vec<Bubbles> {
    lines(t, "bubbles ")
        .map(|l| {
            let list = l.fields["list"].as_array().expect("a list");
            let ints = |b: &serde_json::Value| -> Vec<i64> {
                let b = b.as_array().expect("a bubble");
                b.iter().map(|v| v.as_i64().expect("a number")).collect()
            };
            Bubbles {
                up: l.fields["up"].as_i64() == Some(1),
                list: list
                    .iter()
                    .map(ints)
                    .map(|b| Bubble {
                        at: (b[0], b[1]),
                        drift: (b[2], b[3]),
                        width: b[4],
                        rows: b[6..6 + b[5] as usize].to_vec(),
                    })
                    .collect(),
            }
        })
        .collect()
}

/// The stored traces of the families of card O1 (M6c).
fn endgame_traces() -> Vec<String> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle/traces");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| {
            let n = e.unwrap().file_name().into_string().unwrap();
            let n = n.strip_suffix(".trace")?.to_string();
            let ours = ["db-", "mu-", "tune-", "pl-", "rit-", "end-"];
            ours.iter().any(|p| n.starts_with(p)).then_some(n)
        })
        .collect();
    names.sort();
    names
}

#[test]
fn every_endgame_trace_loads_and_its_own_lines_parse() {
    let names = endgame_traces();
    assert!(names.len() > 40, "{names:?}");
    for name in names {
        let t = oracle::load(&name);
        world_from_trace(&t);
        let ends = endgame_of(&t);
        assert!(ends.iter().all(|e| e.tune.len() == 5), "{name}");
        for b in bubbles_of(&t) {
            assert!(!b.list.is_empty(), "{name}");
        }
    }
}

/// music.c do_play_instrument: a wrong tune by the bridge sets uheard_tune to
/// 1, the five right notes and one more to 2.
#[test]
fn the_tune_the_hero_has_heard_is_read_from_the_lines() {
    let heard = |n: &str| endgame_of(&oracle::load(n)).last().map(|e| e.uheard);
    assert_eq!(heard("tune-wrong-both"), Some(1));
    assert_eq!(heard("tune-long"), Some(2));
    assert_eq!(endgame_of(&oracle::load("tune-long"))[0].tune, "ABCDE");
}

/// The first block's lines are in the world the replay starts from.
#[test]
fn the_world_of_a_trace_has_its_tune_its_events_and_its_bubbles() {
    let long = oracle::load("tune-long");
    let w = world_from_trace(&long);
    let first = &endgame_of(&long)[0];
    assert_eq!(w.dungeon.tune, first.tune);
    assert_eq!(i64::from(w.plight.uevent.uheard_tune), first.uheard);
    let water = oracle::load("pl-water");
    let w = world_from_trace(&water);
    let first = &bubbles_of(&water)[0];
    assert_eq!(w.water.up, first.up);
    assert_eq!(w.level.bubbles.len(), first.list.len());
    for (got, want) in w.level.bubbles.iter().zip(&first.list) {
        assert_eq!((i64::from(got.x), i64::from(got.y)), want.at);
        assert_eq!((i64::from(got.dx), i64::from(got.dy)), want.drift);
        assert_eq!(i64::from(got.bm[0]), want.width);
        let rows: Vec<i64> = got.bm[2..].iter().map(|r| i64::from(*r)).collect();
        assert_eq!(rows, want.rows);
    }
}

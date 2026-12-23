//! M6a M1: C's `mklev` to its end, from the draws of the `level-traps-*` traces.

use std::panic::{catch_unwind, AssertUnwindSafe};

use nethacked_arena::ItemLocation;
use nethacked_sim::oracle::{self, Draw, Loader, TapeMiss, TraceEvent};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, Tile};

use super::mklev_tests::{bare, c_levels};

/// The levels made after the first, by the traces' `^V`.
const TRACES: [&str; 8] = [
    "level-traps-4",
    "level-traps-6",
    "level-traps-9",
    "level-traps-altar",
    "level-traps-fountain",
    "level-traps-grave",
    "level-traps-sink",
    "level-traps-victim",
];

/// The draws after the last typed line: `makelevel`'s and what follows it.
fn last_draws(name: &str) -> Vec<Draw> {
    let t = oracle::load(name);
    let line = |e: &TraceEvent| matches!(e, TraceEvent::Cmd(c) if c.starts_with("line"));
    let from = t.events.iter().rposition(line).unwrap();
    let draw = |e: &TraceEvent| match e {
        TraceEvent::Rng(d) => Some(d.clone()),
        _ => None,
    };
    t.events[from..].iter().filter_map(draw).collect()
}

/// C's draws made the engine's: what is not modelled is left out.
fn engines(mut draws: Vec<Draw>) -> Vec<Draw> {
    // get_rnd_text of an epitaph is handed rn2 itself, whose draw the trace names RND
    for d in draws.iter_mut().filter(|d| d.func == "RND") {
        d.func = "rn2".into();
    }
    draws
}

/// `mklev` of the trace's last level in the engine, and where it left C's draws.
fn run(
    name: &str,
) -> (
    SimulationWorld,
    SimulationWorld,
    Vec<Draw>,
    Option<TapeMiss>,
) {
    let mut levels = c_levels(name);
    let c = levels.pop().unwrap();
    let mut draws = engines(last_draws(name));
    let mut w = bare(&c, Vec::new());
    // C's hero has not moved from her place on the level above yet
    let hero = w.player_id;
    w.arena.actors[hero].coord = levels.last().unwrap().hero_coord();
    w.attach_soft_tape(draws.clone());
    let got = catch_unwind(AssertUnwindSafe(|| w.mklev(&mut Vec::new())));
    draws.truncate(w.tape_taken());
    let miss = got.err().map(|e| *e.downcast::<TapeMiss>().unwrap());
    (w, c, draws, miss)
}

/// What lies where, line by line; the trace lists nothing buried.
fn lines(w: &SimulationWorld) -> Vec<String> {
    let mut out = Vec::new();
    for (x, y) in (0..21).flat_map(|y| (1..80).map(move |x| (x, y))) {
        let at = Coord::new_unchecked(x, y);
        let (sq, tile) = (w.level.sq(at), w.level.get_tile(at));
        let tile = match tile {
            // the old makers make VWALL and HWALL: C's corners and tees are VWALL here
            Tile::Wall { typ } if !typ.horizontal() => &Tile::VWALL,
            // the loader does not say of a stair where it leads
            Tile::BranchStairs { up, .. } => &Tile::Stairs { up: *up },
            _ => tile,
        };
        let hard = (sq.nondiggable, sq.nonpasswall);
        out.push(format!("{x},{y} {tile:?} {hard:?}"));
    }
    out.extend(w.level.traps.iter().map(|(c, t)| {
        let (kind, state) = (t.trap_type, (t.tseen, t.once));
        format!("trap {c:?} {kind:?} {state:?} {:?} {:?}", t.launch, t.vl)
    }));
    for i in w.arena.items.values() {
        if let ItemLocation::Floor(c) = i.location {
            let made = (i.quantity, i.buc, i.enchantment, i.obj.age);
            out.push(format!("{c:?} {:?} {made:?}", i.definition));
        }
    }
    let f = &w.level.flags;
    let counts = (f.nfountains, f.nsinks, f.graveyard, f.has_morgue);
    out.push(format!("flags {counts:?}"));
    out.sort();
    out
}

// C: mklev.c mklev, mktrap, mktrap_victim, mkfount, mksink, mkaltar,
// mineralize, mkmaze.c bound_digging
#[test]
fn each_level_with_traps_is_c_level() {
    let mut traps = 0;
    for name in TRACES {
        let (w, c, draws, miss) = run(name);
        let of = |f: &str| draws.iter().filter(|d| d.site.starts_with(f)).count();
        traps += of("mktrap mklev.c") + of("traptype_rnd");
        assert!(miss.is_none(), "{name}: {miss:?}");
        assert!(of("mineralize") > 0, "{name}");
        let (ours, theirs) = (lines(&w), lines(&c));
        let only = |a: &[String], b: &[String]| -> Vec<String> {
            a.iter().filter(|l| !b.contains(l)).cloned().collect()
        };
        let apart = (only(&ours, &theirs), only(&theirs, &ours));
        assert_eq!(apart, (vec![], vec![]), "{name}");
    }
    assert!(traps > 0, "no draw of mktrap was compared");
}

/// The traps of `des.trap("random")`, eight on each of nine levels: C's types
/// from C's draws at the squares its script chose.
// C: mklev.c mktrap, traptype_rnd
#[test]
fn random_traps_are_c_traps() {
    for depth in 1..=9 {
        let t = oracle::load(&format!("mktrap-rnd-{depth}"));
        let world = |events: &[TraceEvent]| {
            let mut l = Loader::new(&t);
            for e in events {
                l.apply_event(e);
            }
            l.end_group();
            l.world
        };
        let body = |e: &TraceEvent| matches!(e, TraceEvent::Cmd(c) if c.contains("body"));
        let from = t.events.iter().position(body).unwrap();
        let next = |e: &TraceEvent| matches!(e, TraceEvent::Cmd(_));
        let to = from + 1 + t.events[from + 1..].iter().position(next).unwrap();
        let (mut w, c) = (world(&t.events[..from]), world(&t.events[..to]));
        // each call: where get_location tried last, then mktrap's draws
        let (mut calls, mut place) = (Vec::<(Coord, Vec<Draw>)>::new(), Vec::new());
        for e in &t.events[from..to] {
            let TraceEvent::Rng(d) = e else { continue };
            if d.site.starts_with("get_location") {
                place.push(d.result as usize);
            } else if !d.site.starts_with("nhl_rn2") {
                if let [.., x, y] = place[..] {
                    calls.push((Coord::new_unchecked(x, y), Vec::new()));
                    place.clear();
                }
                calls.last_mut().unwrap().1.push(d.clone());
            }
        }
        assert_eq!(calls.len(), 8);
        for (at, draws) in calls {
            w.attach_tape(draws);
            w.mktrap(0, 0x2, None, Some(at), &mut Vec::new());
            assert_eq!(w.tape_left(), 0, "level {depth} {at:?}");
        }
        let kinds = |w: &SimulationWorld| {
            let traps = w.level.traps.iter();
            let mut v: Vec<_> = traps
                .map(|(c, t)| format!("{c:?} {:?}", t.trap_type))
                .collect();
            v.sort();
            v
        };
        assert_eq!(kinds(&w), kinds(&c), "level {depth}");
    }
}

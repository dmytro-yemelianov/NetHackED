//! M6a M1: C's `mklev` to its end, from the draws of the `level-traps-*` traces.

use std::panic::{catch_unwind, AssertUnwindSafe};

use nethacked_arena::ItemLocation;
use nethacked_sim::oracle::{self, Draw, Loader, TapeMiss, TraceEvent};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, Tile, TrapType};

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

fn made(x: i64, result: i64) -> Draw {
    Draw {
        func: "rn2".into(),
        args: vec![x],
        result,
        site: "the engine's own".into(),
    }
}

/// C's draws made the engine's: what is not modelled is left out, and Sokoban's stairs move
/// to depth 4, where the engine has them.
fn engines(depth: usize, mut draws: Vec<Draw>) -> Vec<Draw> {
    // hole_destination: the engine's main dungeon has no level below 5 (M6c);
    // wipeout_text: the rubouts of an engraving (M7)
    draws.retain(|d| {
        !["hole_destination", "wipeout_text"]
            .iter()
            .any(|f| d.site.starts_with(f))
    });
    // get_rnd_text of an epitaph is handed rn2 itself, whose draw the trace names RND
    for d in draws.iter_mut().filter(|d| d.func == "RND") {
        d.func = "rn2".into();
    }
    let at = |draws: &[Draw], s: &str| draws.iter().position(|d| d.site.starts_with(s));
    // random_engraving: the graffiti's text and place (M7)
    while let Some(from) = at(&draws, "random_engraving") {
        let objects = |d: &Draw| d.site == "fill_ordinary_room mklev.c:1161";
        let to = from + draws[from..].iter().position(objects).unwrap();
        draws.drain(from..to);
    }
    let vault = at(&draws, "makelevel mklev.c:1335");
    if depth == 4 {
        draws.retain(|d| !d.site.starts_with("mk_knox_portal"));
    } else if let Some(i) = vault.filter(|_| at(&draws, "mk_knox_portal").is_none()) {
        draws.insert(i, made(3, 1));
    }
    if depth > 4 {
        let fill = at(&draws, "makelevel mklev.c:1405").unwrap();
        let stairs = |d: &Draw| d.site.starts_with("generate_stairs_find_room");
        // the last of the three finds the branch's
        if let Some(i) = draws[..fill]
            .iter()
            .rposition(stairs)
            .filter(|i| fill - i < 9)
        {
            draws.drain(i..fill);
        }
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
    let mut draws = engines(c.depth, last_draws(name));
    loop {
        let mut w = bare(&c, Vec::new());
        // C's hero has not moved from her place on the level above yet
        let hero = w.player_id;
        w.arena.actors[hero].coord = levels.last().unwrap().hero_coord();
        w.attach_soft_tape(draws.clone());
        let got = catch_unwind(AssertUnwindSafe(|| w.mklev(&mut Vec::new())));
        let n = w.tape_taken();
        let Err(e) = got else {
            draws.truncate(n);
            return (w, c, draws, None);
        };
        let miss = *e.downcast::<TapeMiss>().unwrap();
        // the stairs to the engine's Sokoban
        let before_fill = draws
            .get(n)
            .is_some_and(|d| d.site == "makelevel mklev.c:1405");
        if c.depth == 4 && before_fill && !draws[..n].is_empty() && !miss.rust.contains("fill.rs") {
            let x = miss.rust[4..].split(')').next().unwrap().parse().unwrap();
            draws.insert(n, made(x, 0));
            continue;
        }
        draws.truncate(n);
        return (w, c, draws, Some(miss));
    }
}

/// What lies where, line by line; the trace lists nothing buried.
fn lines(w: &SimulationWorld) -> Vec<String> {
    let mut out = Vec::new();
    for (x, y) in (0..21).flat_map(|y| (1..80).map(move |x| (x, y))) {
        let at = Coord::new_unchecked(x, y);
        let (sq, tile) = (w.level.sq(at), w.level.get_tile(at));
        // Sokoban's stairs are the engine's, or C's, alone
        let skip = matches!(tile, Tile::BranchStairs { .. } | Tile::Stairs { up: true });
        let tile = match tile {
            _ if skip => &Tile::Room,
            // the old makers make VWALL and HWALL: C's corners and tees are VWALL here
            Tile::Wall { typ } if !typ.horizontal() => &Tile::VWALL,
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

/// Where the engine leaves C's draws before the end, and why.
const STOPS: [(&str, &str, &str); 3] = [
    ("level-traps-6", "fill_ordinary_room mklev.c:1040", ORACLE),
    (
        "level-traps-altar",
        "fill_ordinary_room mklev.c:1040",
        ORACLE,
    ),
    // the stairs that C has on this level take the first square
    ("level-traps-9", "somey mkroom.c:674", ORACLE),
];
const ORACLE: &str = "the dungeon of C: where the Oracle and Sokoban are (M6c)";

// C: mklev.c mklev, mktrap, mktrap_victim, mkfount, mksink, mkaltar,
// mineralize, mkmaze.c bound_digging
#[test]
fn each_level_with_traps_is_c_level() {
    let (mut traps, mut ends) = (0, 0);
    for name in TRACES {
        let (w, c, draws, miss) = run(name);
        let of = |f: &str| draws.iter().filter(|d| d.site.starts_with(f)).count();
        traps += of("mktrap mklev.c") + of("traptype_rnd");
        let stop = STOPS.iter().find(|s| s.0 == name);
        if let Some((_, site, why)) = stop {
            let c = miss.and_then(|m| m.c).map(|d| d.site);
            assert_eq!(c.as_deref(), Some(*site), "{name}: {why}");
            continue;
        }
        assert!(miss.is_none(), "{name}: {miss:?}");
        assert!(of("mineralize") > 0, "{name}");
        assert_eq!(lines(&w), lines(&c), "{name}");
        ends += 1;
    }
    assert_eq!(ends, TRACES.len() - STOPS.len());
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
            // the engine's main dungeon ends at 5 (M6c), so a hole of level 4
            // has one level to fall and one draw
            let last = calls.last().and_then(|c| c.1.last());
            let more = last.is_some_and(|l| l.site == d.site);
            let hole = d.site.starts_with("hole_destination");
            let deep = hole && (depth > 4 || (depth == 4 && more));
            if d.site.starts_with("get_location") {
                place.push(d.result as usize);
            } else if !deep && !d.site.starts_with("nhl_rn2") {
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
        // no hole on the engine's last level of the main dungeon (M6c)
        let kind = |t: TrapType| match t {
            TrapType::Hole | TrapType::TrapDoor if depth > 4 => TrapType::RockFall,
            t => t,
        };
        let kinds = |w: &SimulationWorld| {
            let traps = w.level.traps.iter();
            let mut v: Vec<_> = traps
                .map(|(c, t)| format!("{c:?} {:?}", kind(t.trap_type)))
                .collect();
            v.sort();
            v
        };
        assert_eq!(kinds(&w), kinds(&c), "level {depth}");
    }
}

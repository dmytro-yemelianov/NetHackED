//! M6a X2: the loader of the terrain traces (`tests/oracle/README.md`, *Terrain*).

use std::collections::BTreeSet;

use nethacked_core::ActionAst;
use nethacked_sim::carry_over::DigInfo;
use nethacked_sim::oracle::{
    self, block_of, hero_diff, hero_fields, level_diff, sq_diff, sq_fields, world_from_trace,
    Fields, Loader, StateLine, Trace, TraceEvent,
};
use nethacked_types::{Coord, Tile, TrapVl};
use serde_json::{json, Value};

use nethacked_sim::SimulationWorld;

#[path = "support/made.rs"]
mod support_made;

fn names() -> Vec<String> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle/traces");
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .expect("the traces")
        .filter_map(|e| {
            let name = e.expect("an entry").file_name().into_string().ok()?;
            name.strip_suffix(".trace").map(str::to_string)
        })
        .collect();
    out.sort();
    out
}

/// The state lines before the first command: the blocks the trace starts with.
fn first_lines(t: &Trace) -> Vec<StateLine> {
    let state = |e: &TraceEvent| match e {
        TraceEvent::State { tag, text } => Some(StateLine::parse(tag, text).expect("a line")),
        _ => None,
    };
    let lines = t.events.iter().skip_while(|e| state(e).is_none());
    lines.map_while(state).collect()
}

/// The lines of the current level: from the `level begin` without `stash`.
fn current_block(lines: &[StateLine]) -> &[StateLine] {
    let begin = |l: &StateLine| l.tag == "level" && l.words.first().is_some_and(|w| w == "begin");
    let at = lines.iter().rposition(begin).unwrap_or(0);
    &lines[at..]
}

fn coord(l: &StateLine) -> Coord {
    let n = |i| l.word_int(i).expect("a coordinate") as usize;
    Coord::new_unchecked(n(0), n(1))
}

/// The terrain fields of a line of the first block, written back by the world.
fn check_line(name: &str, w: &nethacked_sim::SimulationWorld, l: &StateLine) {
    let word = l.words.first().map(String::as_str);
    match (l.tag.as_str(), word) {
        ("sq", _) => {
            let Some(want) = l.fields.get("trap").and_then(Value::as_object) else {
                return;
            };
            let got = sq_fields(w, coord(l))["trap"].clone();
            for (k, v) in want {
                assert_eq!(&got[k], v, "{name}: trap.{k} at {:?}", coord(l));
            }
            // what an older line lacks is written as nothing
            for (k, v) in got.as_object().into_iter().flatten() {
                assert!(want.contains_key(k) || *v == json!(0), "{name}: {k}={v}");
            }
        }
        ("level", Some("regions")) => {
            let written = block_of(w);
            let line = written.iter().find(|b| b.starts_with("level regions"));
            let line = line.expect("the block has its regions");
            let (_, list) = line.split_once(" list=").expect("a list");
            let list: Value = serde_json::from_str(list).expect("JSON");
            assert_eq!(list, l.fields["list"], "{name}: regions");
        }
        ("hero", _) => {
            let got = hero_fields(w);
            for k in ["utotype", "uinwater", "digging"] {
                if let Some(v) = l.fields.get(k) {
                    assert_eq!(&got[k], v, "{name}: hero.{k}");
                }
            }
        }
        _ => {}
    }
}

#[test]
fn every_trace_loads_and_writes_its_terrain_back_and_holds_its_timers() {
    let mut skipped = BTreeSet::new();
    for name in names() {
        let t = oracle::load(&name);
        let lines = first_lines(&t);
        if lines.is_empty() {
            continue;
        }
        let mut l = Loader::new(&t);
        for line in &lines {
            l.apply(line);
        }
        l.end_group();
        for line in current_block(&lines) {
            check_line(&name, &l.world, line);
        }
        assert_eq!(l.timers_diff(&l.world), Vec::<String>::new(), "{name}");
        // the rest of the trace, to its end
        for e in &t.events {
            if matches!(e, TraceEvent::State { .. }) {
                l.apply_event(e);
            } else {
                l.end_group();
            }
        }
        l.end_group();
        skipped.extend(l.skipped);
    }
    // nothing of M6a's is dropped; what the engine has no place for is named
    for gone in [
        "level.regions",
        "level.timers",
        "hero.utotype",
        "hero.digging",
    ] {
        assert!(!skipped.contains(gone), "{gone}");
    }
    assert!(!skipped.contains("level.timers (kind 1, function 8)"));
    assert!(!skipped.iter().any(|s| s.starts_with("sq.trap")));
}

#[test]
fn a_block_of_a_terrain_world_is_a_fixed_point() {
    for name in [
        "level-traps-4",
        "gas-scroll",
        "dig-interrupt",
        "trap-sqky-board-hero",
        "ice-melt-hero",
    ] {
        let block = block_of(&world_from_trace(&oracle::load(name)));
        let again = oracle::parse(&block.join("\n")).expect("the block parses");
        assert_eq!(block_of(&world_from_trace(&again)), block, "{name}");
    }
}

#[test]
fn a_planted_difference_in_each_field_of_a_trap_is_found() {
    let w = world_from_trace(&oracle::load("level-traps-4"));
    let traps: Vec<Coord> = w.level.traps.iter().map(|(c, _)| *c).collect();
    let c = traps[0];
    let model = sq_fields(&w, c);
    let found = |plant: &dyn Fn(&mut nethacked_types::TrapRecord)| {
        let mut bad = w.clone();
        plant(bad.level.traps.get_mut(&c).expect("the trap"));
        sq_diff(&bad, c, &model)
    };
    let has = |d: Vec<String>, f: &str| assert!(d.iter().any(|n| n == f), "{f}: {d:?}");
    has(found(&|t| t.tseen = !t.tseen), "trap");
    has(found(&|t| t.once = !t.once), "trap.once");
    has(found(&|t| t.madeby_u = !t.madeby_u), "trap.madeby_u");
    has(found(&|t| t.dst = Some((3, 4))), "trap.dnum");
    has(found(&|t| t.dst = Some((3, 4))), "trap.dlevel");
    has(
        found(&|t| t.launch = Some(Coord::new_unchecked(3, 4))),
        "trap.launch",
    );
    has(found(&|t| t.vl = TrapVl::LaunchOtyp(5)), "trap.launch_otyp");
}

#[test]
fn a_planted_difference_in_the_union_of_a_trap_is_found() {
    let mut seen = BTreeSet::new();
    for name in names() {
        let t = oracle::load(&name);
        for l in first_lines(&t) {
            let Some(trap) = l.fields.get("trap").and_then(Value::as_object) else {
                continue;
            };
            for key in ["launch2", "conjoined", "tnote"] {
                if !trap.contains_key(key) || !seen.insert(key) {
                    continue;
                }
                let mut w = world_from_trace(&t);
                let c = coord(&l);
                let model = sq_fields(&w, c);
                let rec = w.level.traps.get_mut(&c).expect("the trap");
                rec.vl = match rec.vl {
                    TrapVl::Launch2(_) => TrapVl::Launch2(Coord::new_unchecked(1, 1)),
                    TrapVl::Conjoined(v) => TrapVl::Conjoined(v ^ 1),
                    TrapVl::Tnote(v) => TrapVl::Tnote(v ^ 1),
                    other => panic!("{name}: {key} held as {other:?}"),
                };
                let d = sq_diff(&w, c, &model);
                assert!(d.contains(&format!("trap.{key}")), "{name}: {d:?}");
            }
        }
    }
    assert_eq!(seen.len(), 3, "{seen:?}");
}

#[test]
fn a_planted_difference_in_walls_flags_regions_and_hero_is_found() {
    let w = world_from_trace(&oracle::load("level-traps-4"));
    let wall = Coord::new_unchecked(10, 5);
    let mut bad = w.clone();
    let room = bad.level.sq.entry(wall).or_default();
    (room.nondiggable, room.nonpasswall) = (!room.nondiggable, !room.nonpasswall);
    let mut model: Fields = sq_fields(&w, wall);
    let held = w.level.sq.get(&wall).copied().unwrap_or_default();
    model.insert("roomno".into(), held.roomno.into());
    model.insert("edge".into(), i64::from(held.edge).into());
    model.insert("horizontal".into(), i64::from(held.horizontal).into());
    model.insert("typ".into(), 1.into());
    let d = sq_diff(&bad, wall, &model);
    assert!(d.contains(&"nondiggable".to_string()), "{d:?}");
    assert!(d.contains(&"nonpasswall".to_string()), "{d:?}");

    let mut bad = w.clone();
    bad.level.flags.nfountains += 1;
    assert_eq!(level_diff(&bad, &w), ["flags"]);

    let t = oracle::load("gas-poison");
    let mut l = Loader::new(&t);
    for e in &t.events {
        l.apply_event(e);
        if !l.world.level.regions.is_empty() {
            break;
        }
    }
    let mut bad = l.world.clone();
    bad.level.regions[0].arg += 1;
    assert_eq!(level_diff(&bad, &l.world), ["regions"]);

    let want = hero_fields(&w);
    let mut bad = w.clone();
    bad.carry.goto.utotype = 2;
    bad.plight.uinwater = true;
    bad.carry.digging = DigInfo {
        effort: 3,
        ..DigInfo::default()
    };
    let d = hero_diff(&bad, &want);
    for f in ["utotype", "uinwater", "digging"] {
        assert!(d.contains(&f.to_string()), "{f}: {d:?}");
    }
}

#[test]
fn a_planted_difference_in_a_timer_is_found() {
    let t = oracle::load("level-traps-4");
    let mut l = Loader::new(&t);
    for line in &first_lines(&t) {
        l.apply(line);
    }
    l.end_group();
    assert!(!l.world.object_timers.entries().is_empty(), "a corpse's");
    let mut bad = l.world.clone();
    let target = bad.object_timers.entries()[0].target;
    bad.cancel_object_timers(target);
    assert_eq!(l.timers_diff(&bad).len(), 1);
}

#[test]
fn a_second_level_is_a_visited_one_that_the_engine_goes_down_to() {
    let t = oracle::load("fall-pet");
    let mut w = world_from_trace(&t);
    assert_eq!(w.depth, 1);
    let (key, stored) = &w.stored_levels[0];
    assert_eq!((w.stored_levels.len(), key.1), (1, 2));
    let tiles = stored.level.tiles.clone();
    // the scene has no down stairs: one is put under the hero
    let here = w.arena.actors[w.player_id].coord;
    support_made::stairs_at(&mut w, here, false);
    w.step_player_action(ActionAst::Descend);
    assert_eq!(w.depth, 2);
    assert_eq!(w.level.tiles, tiles, "the stored level, not a new one");
}

#[test]
fn the_loader_follows_the_change_of_level_in_the_trace() {
    let t = oracle::load("fall-pet");
    let mut l = Loader::new(&t);
    for e in &t.events {
        if matches!(e, TraceEvent::State { .. }) {
            l.apply_event(e);
        } else {
            l.end_group();
        }
    }
    l.end_group();
    assert_eq!(l.world.depth, 2);
    let stored: Vec<usize> = l.world.stored_levels.iter().map(|(k, _)| k.1).collect();
    assert_eq!(
        stored,
        [1],
        "the level she left, and no copy of the one she is on"
    );
}

#[test]
fn the_melt_timer_of_a_square_is_loaded_and_a_planted_difference_is_found() {
    let t = oracle::load("ice-melt-hero");
    let mut l = Loader::new(&t);
    for line in &first_lines(&t) {
        l.apply(line);
    }
    l.end_group();
    let block = block_of(&l.world);
    let timers = block.iter().find(|b| b.starts_with("level timers"));
    let (_, list) = timers.and_then(|b| b.split_once(" list=")).expect("a list");
    let list: Value = serde_json::from_str(list).expect("JSON");
    assert_eq!(
        list,
        json!([{"kind": 1, "func": 8, "when": 5, "x": 10, "y": 5}])
    );
    assert!(l.timers_diff(&l.world).is_empty());
    let mut bad = l.world.clone();
    let target = bad.object_timers.entries()[0].target;
    bad.cancel_object_timers(target);
    assert_eq!(l.timers_diff(&bad).len(), 1);
}

/// [`sq_fields`] with the square's `roomno`, which it does not write.
fn room_model(w: &nethacked_sim::SimulationWorld, c: Coord) -> Fields {
    let mut model = sq_fields(w, c);
    let room = w.level.sq.get(&c).copied().unwrap_or_default();
    model.insert("roomno".into(), room.roomno.into());
    model
}

#[test]
fn a_planted_difference_in_the_horizontal_of_a_fountain_and_a_grave_is_found() {
    let w = world_from_trace(&oracle::load("level-traps-sink"));
    let c = Coord::new_unchecked(67, 16);
    let model = room_model(&w, c);
    assert_eq!(model["horizontal"], 1);
    let mut plain = model.clone();
    plain.remove("horizontal");
    assert_eq!(sq_diff(&w, c, &plain), ["typ"]);
    let mut bad = w.clone();
    let (looted, warned, blessed) = (false, false, false);
    bad.level.set_tile(
        c,
        Tile::Fountain {
            looted,
            warned,
            blessed,
        },
    );
    assert_eq!(sq_diff(&bad, c, &model), ["typ"]);

    // the trace's grave
    let c = Coord::new_unchecked(56, 17);
    let model = room_model(&w, c);
    let mut bad = w.clone();
    let (disturbed, empty) = (true, false);
    bad.level.set_tile(c, Tile::Grave { disturbed, empty });
    assert_eq!(sq_diff(&bad, c, &model), ["typ"]);
    let mut moved = model.clone();
    moved.insert("horizontal".into(), 1.into());
    assert_eq!(sq_diff(&w, c, &moved), ["typ"]);
}

#[test]
fn a_blessed_fountain_of_a_trace_loads_as_one_and_is_written_back() {
    let w = world_from_trace(&oracle::load("level-traps-sink"));
    let c = Coord::new_unchecked(67, 16);
    // C mklev.c mkfount: `blessedftn` is `horizontal`
    assert!(matches!(
        w.level.get_tile(c),
        Tile::Fountain { blessed: true, .. }
    ));
    let again = oracle::parse(&block_of(&w).join("\n")).expect("the block parses");
    assert_eq!(
        world_from_trace(&again).level.get_tile(c),
        w.level.get_tile(c)
    );
}

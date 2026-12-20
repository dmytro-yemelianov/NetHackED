//! M5c X2: the loader of the shop, temple, vault and run traces of O1.
//!
//! How a card replays a scene: `oracle::load(name)` reads the trace, `world_from_trace` is the
//! world of its first block, `replay_turns` plays the hero's commands from it and compares the
//! state lines after each (a function of another card is its X1 stub, so the replay is compared
//! up to the stub), and `replay_calls(&t, "function", adapter)` replays the calls of one C function.
//! See `a_shop_scene_replays_from_its_first_block`.

use nethacked_sim::oracle::{
    self, block_of, hero_diff, hero_fields, level_diff, mon_diff, mon_fields, replay_turns,
    sq_diff, sq_fields, Fields, Loader, MonLine, StateLine, Trace, TraceEvent,
};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, DoorState, Tile};
use serde_json::{json, Value};

type Edit = (&'static str, fn(&mut SimulationWorld));

const PREFIXES: [&str; 6] = [
    "level-plain-",
    "level-door-",
    "shop-",
    "temple-",
    "vault-",
    "run-",
];

fn names() -> Vec<String> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle/traces");
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter_map(|n| n.strip_suffix(".trace").map(str::to_string))
        .filter(|n| PREFIXES.iter().any(|p| n.starts_with(p)))
        .collect();
    out.sort();
    out
}

/// The world once `pred` holds after a state line of the trace.
fn world_where(name: &str, pred: impl Fn(&SimulationWorld) -> bool) -> SimulationWorld {
    let t = oracle::load(name);
    let mut l = Loader::new(&t);
    for e in &t.events {
        l.apply_event(e);
        if matches!(e, TraceEvent::State { .. }) && pred(&l.world) {
            l.end_group();
            return l.world;
        }
    }
    panic!("{name}: the condition never holds");
}

fn end_world(name: &str) -> SimulationWorld {
    let t = oracle::load(name);
    let mut l = Loader::new(&t);
    t.events.iter().for_each(|e| {
        l.apply_event(e);
    });
    l.end_group();
    l.world
}

fn first_block(t: &Trace, tag: &str, word: Option<&str>) -> Vec<StateLine> {
    let mut out = Vec::new();
    let mut began = false;
    for e in &t.events {
        let TraceEvent::State { tag: g, text } = e else {
            if began {
                break;
            }
            continue;
        };
        began |= g == "level" && text.starts_with("begin");
        if g == tag && began {
            let line = StateLine::parse(g, text).unwrap();
            if word.is_none_or(|w| line.words.first().map(String::as_str) == Some(w)) {
                out.push(line);
            }
        }
    }
    out
}

fn lines_of(block: &[String], prefix: &str) -> Vec<StateLine> {
    let tag_rest = |s: &String| {
        s.split_once(' ')
            .map(|(a, b)| (a.to_string(), b.to_string()))
    };
    block
        .iter()
        .filter(|s| s.starts_with(prefix))
        .filter_map(tag_rest)
        .map(|(a, b)| StateLine::parse(&a, &b).unwrap())
        .collect()
}

#[test]
fn every_new_trace_loads() {
    let all = names();
    assert_eq!(all.len(), 42, "{all:?}");
    for name in &all {
        let t = oracle::load(name);
        let mut l = Loader::new(&t);
        for e in &t.events {
            l.apply_event(e);
        }
        l.end_group();
        let held = [
            "eshk",
            "epri",
            "egd",
            "unpaid",
            "no_charge",
            "ushops",
            "roomno",
        ];
        for k in &l.skipped {
            assert!(
                !held.iter().any(|h| k.contains(h)),
                "{name}: {k} is held now"
            );
        }
    }
}

#[test]
fn every_new_trace_replays_without_a_panic() {
    for name in names() {
        let r = replay_turns(&oracle::load(&name));
        assert!(r.agreed <= r.played, "{name}");
    }
}

#[test]
fn a_shop_scene_replays_from_its_first_block() {
    let t = oracle::load("shop-general");
    let r = replay_turns(&t);
    println!("{}", r.summary());
    assert!(r.commands > 0 && r.played > 0);
    assert!(!r
        .skipped
        .iter()
        .any(|k| k.contains("eshk") || k.contains("unpaid")));
}

#[test]
fn the_rooms_doors_and_room_numbers_are_written_back_as_read() {
    for name in [
        "shop-general",
        "level-door-02",
        "vault-fred",
        "temple-cross",
        "shop-candle",
    ] {
        let t = oracle::load(name);
        let block = block_of(&oracle::world_from_trace(&t));
        for tag in ["room", "doors"] {
            let want: Vec<_> = first_block(&t, "level", Some(tag))
                .into_iter()
                .map(|l| (l.words, l.fields))
                .collect();
            let got: Vec<_> = lines_of(&block, &format!("level {tag}"))
                .into_iter()
                .map(|l| (l.words, l.fields))
                .collect();
            assert!(!want.is_empty(), "{name} {tag}");
            assert_eq!(got, want, "{name} level {tag}");
        }
        let plane = |lines: Vec<StateLine>| -> Vec<Value> {
            lines.iter().map(|l| l.fields["roomno"].clone()).collect()
        };
        let rows = plane(first_block(&t, "level", Some("row")));
        assert_eq!(plane(lines_of(&block, "level row")), rows, "{name} roomno");
    }
}

#[test]
fn every_shop_type_is_a_room_of_its_own_rtype() {
    let mut seen = std::collections::BTreeSet::new();
    for name in names().iter().filter(|n| n.starts_with("shop-")) {
        let w = oracle::world_from_trace(&oracle::load(name));
        seen.extend(w.level.rooms.iter().map(|r| r.rtype));
    }
    for rtype in [14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25] {
        assert!(seen.contains(&rtype), "no shop of type {rtype}: {seen:?}");
    }
}

#[test]
fn a_shopkeeper_a_priestess_and_a_guard_are_written_back_as_read() {
    for (name, key) in [
        ("shop-sell", "eshk"),
        ("temple-cross", "epri"),
        ("vault-fred", "egd"),
    ] {
        let w = if key == "egd" {
            guard_world()
        } else {
            end_world(name)
        };
        let line = w.fmon().into_iter().find_map(|id| {
            let f = mon_fields(&w, id);
            f.contains_key(key)
                .then_some((w.arena.actors[id].mon.m_id, f))
        });
        let (m_id, f) = line.unwrap_or_else(|| panic!("{name}: no {key}"));
        assert_eq!(
            mon_diff(&w, &MonLine::from_fields(m_id, f)),
            Vec::<String>::new()
        );
    }
}

fn guard_world() -> SimulationWorld {
    world_where("vault-fred", |w| {
        w.fmon().iter().any(|id| {
            w.arena.actors[*id]
                .mon
                .egd
                .as_ref()
                .is_some_and(|e| e.fcend > 0)
        })
    })
}

fn bump(v: &Value) -> Value {
    match v {
        Value::Number(n) => (n.as_i64().unwrap() + 1).into(),
        Value::String(s) => format!("{s}x").into(),
        Value::Array(a) => {
            let mut a = a.clone();
            a.push(json!([1, 1]));
            a.into()
        }
        other => other.clone(),
    }
}

/// Plants a difference in each key of the extension `ext` of the first monster that has it.
fn plant_each(world: &SimulationWorld, ext: &str) -> usize {
    let id = world
        .fmon()
        .into_iter()
        .find(|id| mon_fields(world, *id).contains_key(ext))
        .expect("a monster with the extension");
    let (m_id, f) = (world.arena.actors[id].mon.m_id, mon_fields(world, id));
    let mut n = 0;
    for key in f[ext].as_object().unwrap().keys() {
        let mut line = f.clone();
        line.get_mut(ext).unwrap()[key] = bump(&f[ext][key]);
        let diff = mon_diff(world, &MonLine::from_fields(m_id, line));
        assert_eq!(diff, vec![ext.to_string()], "{ext}.{key}");
        n += 1;
    }
    n
}

#[test]
fn a_planted_difference_in_each_field_of_eshk_epri_and_egd_is_found() {
    let billed = world_where("shop-armor", |w| {
        w.fmon().iter().any(|id| {
            w.arena.actors[*id]
                .mon
                .eshk
                .as_ref()
                .is_some_and(|e| e.billct() > 0)
        })
    });
    assert_eq!(plant_each(&billed, "eshk"), 20);
    assert_eq!(plant_each(&end_world("temple-cross"), "epri"), 10);
    let guard = world_where("vault-fred", |w| {
        w.fmon().iter().any(|id| {
            w.arena.actors[*id]
                .mon
                .egd
                .as_ref()
                .is_some_and(|e| e.fcend > 0)
        })
    });
    assert_eq!(plant_each(&guard, "egd"), 14);
    // each field of one bill entry, and the fake corridor's
    let id = billed
        .fmon()
        .into_iter()
        .find(|i| billed.arena.actors[*i].mon.isshk)
        .unwrap();
    for at in 0..4 {
        let mut f = mon_fields(&billed, id);
        f.get_mut("eshk").unwrap()["bill"][0][at] = 987654.into();
        let line = MonLine::from_fields(billed.arena.actors[id].mon.m_id, f);
        assert_eq!(
            mon_diff(&billed, &line),
            vec!["eshk".to_string()],
            "bill[0][{at}]"
        );
    }
    let id = guard
        .fmon()
        .into_iter()
        .find(|i| guard.arena.actors[*i].mon.isgd)
        .unwrap();
    for at in 0..4 {
        let mut f = mon_fields(&guard, id);
        f.get_mut("egd").unwrap()["fakecorr"][0][at] = 77.into();
        let line = MonLine::from_fields(guard.arena.actors[id].mon.m_id, f);
        assert_eq!(
            mon_diff(&guard, &line),
            vec!["egd".to_string()],
            "fakecorr[0][{at}]"
        );
    }
}

#[test]
fn the_hero_keys_of_o1_are_applied_written_back_and_compared() {
    let w = world_where("vault-fred", |w| w.hero_rooms.uinvault > 0);
    let w2 = world_where("shop-general", |w| w.hero_rooms.ushops[0] != 0);
    // no trace has a run or a travel in progress at a hero line: a line of its own sets them
    let mut l = Loader::new(&oracle::load("run-travel"));
    l.apply(&StateLine::parse("hero", "run=8 travel=1 tx=5 ty=6").unwrap());
    let (t, r) = (l.world.clone(), l.world);
    assert!(t.move_ctx.run == 8 && (t.hero_rooms.tx, t.hero_rooms.ty) == (5, 6));
    for (name, w) in [("uinvault", &w), ("ushops", &w2), ("travel", &t)] {
        let f = hero_fields(w);
        assert!(hero_diff(w, &f).is_empty(), "{name}");
    }
    let mut seen = 0;
    for (key, w) in [
        ("uinvault", &w),
        ("ushops", &w2),
        ("ushops0", &w2),
        ("tx", &t),
        ("ty", &t),
        ("travel", &t),
        ("run", &r),
    ] {
        let mut f: Fields = hero_fields(w);
        f.insert(
            key.into(),
            if key.starts_with("ushops") {
                json!([9])
            } else {
                bump(&f[key])
            },
        );
        assert_eq!(hero_diff(w, &f), vec![key.to_string()]);
        seen += 1;
    }
    assert_eq!(seen, 7);
}

#[test]
fn a_planted_difference_in_a_door_edge_orientation_or_room_number_is_found() {
    let w = end_world("level-door-02");
    let mut doors: Vec<Coord> = (w.level.sq.iter())
        .filter(|(c, _)| {
            let tile = w.level.get_tile(**c);
            matches!(tile, Tile::Door { state, .. } if *state != DoorState::NoDoor)
        })
        .map(|(c, _)| *c)
        .collect();
    doors.sort_by_key(|c| (c.x, c.y));
    let c = *doors.first().expect("a door");
    let model = |f: &dyn Fn(&mut Fields)| {
        let mut m = sq_fields(&w, c);
        let s = w.level.sq[&c];
        for (k, v) in [
            ("roomno", s.roomno as i64),
            ("edge", s.edge as i64),
            ("horizontal", s.horizontal as i64),
        ] {
            m.insert(k.into(), v.into());
        }
        f(&mut m);
        m
    };
    assert!(sq_diff(&w, c, &model(&|_| {})).is_empty());
    for key in ["roomno", "edge", "horizontal"] {
        let m = model(&|m| {
            m.insert(key.into(), (m[key].as_i64().unwrap() ^ 1).into());
        });
        assert_eq!(sq_diff(&w, c, &m), vec![key.to_string()]);
    }
    // a door's mask is C's `flags` (rm.h:213), held as the door's `Tile`: found as the terrain
    let m = model(&|m| {
        m.insert("flags".into(), (if m["flags"] == 4 { 2 } else { 4 }).into());
    });
    assert_eq!(sq_diff(&w, c, &m), vec!["typ".to_string()]);
    let edge = w.level.sq.iter().any(|(_, s)| s.edge);
    let numbered = w.level.sq.values().any(|s| s.roomno >= 3);
    assert!(edge && numbered, "edge {edge}, numbered {numbered}");
}

#[test]
fn a_planted_difference_in_a_room_or_the_doors_is_found() {
    let w = end_world("shop-general");
    assert!(level_diff(&w, &w.clone()).is_empty());
    let edits: [Edit; 8] = [
        ("rooms", |w| w.level.rooms[0].rtype = 15),
        ("rooms", |w| w.level.rooms[0].orig_rtype = 15),
        ("rooms", |w| w.level.rooms[0].irregular = true),
        ("rooms", |w| w.level.rooms[0].doorct += 1),
        ("rooms", |w| w.level.rooms[0].nsubrooms += 1),
        ("rooms", |w| w.level.rooms[0].fdoor += 1),
        ("rooms", |w| w.level.rooms[0].resident = None),
        ("doors", |w| w.level.doors.push(Coord::new_unchecked(1, 1))),
    ];
    for (part, edit) in edits {
        let mut w2 = w.clone();
        edit(&mut w2);
        assert_eq!(level_diff(&w2, &w), vec![part]);
    }
}

#[test]
fn the_unpaid_and_no_charge_flags_of_an_object_are_held_and_compared() {
    for (name, flag) in [("shop-armor", "unpaid"), ("shop-sell", "no_charge")] {
        let w = world_where(name, |w| {
            let pack = &hero_fields(w)["pack"];
            pack.to_string().contains(&format!("\"{flag}\":1"))
                || oracle::block_of(w)
                    .iter()
                    .any(|l| l.contains(&format!("\"{flag}\":1")))
        });
        let mut f = hero_fields(&w);
        assert!(hero_diff(&w, &f).is_empty());
        let text = f["pack"].to_string();
        if text.contains(&format!("\"{flag}\":1")) {
            f.insert(
                "pack".into(),
                serde_json::from_str(
                    &text.replace(&format!("\"{flag}\":1"), &format!("\"{flag}\":0")),
                )
                .unwrap(),
            );
            let diff = hero_diff(&w, &f);
            assert!(diff.iter().any(|d| d.contains(flag)), "{diff:?}");
        } else {
            // the flag is on a floor object or a monster's: the block writes it back
            assert!(block_of(&w)
                .iter()
                .any(|l| l.contains(&format!("\"{flag}\":1"))));
        }
    }
}

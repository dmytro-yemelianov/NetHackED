//! M5c X2: the loader of the shop, temple, vault and run traces of O1.
//!
//! How a card replays a scene: `oracle::load(name)` reads the trace, `world_from_trace` is the
//! world of its first block, `replay_turns` plays the hero's commands from it and compares the
//! state lines after each. `replay_turns` stops at the first difference of any kind: it does not
//! excuse one that follows an X1 stub, it records the first stub the failing command entered
//! (`TurnDiff::stub`). `replay_calls(&t, "function", adapter)` replays the calls of one C
//! function and is the replay that excuses a difference by the stub entered before it.
//! See `a_shop_scene_replays_from_its_first_block`, and
//! `every_new_trace_replay_stops_where_a_card_owns_the_stop` for where each trace stops.

use nethacked_sim::oracle::{
    self, block_of, hero_diff, hero_fields, level_diff, mon_diff, mon_fields, replay_turns,
    sq_diff, sq_fields, DiffKind, Fields, Loader, MonLine, StateLine, Trace, TraceEvent,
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
    assert_eq!(all.len(), 46, "{all:?}"); // and run-fork, shop-pay-leave, shop-credit, shop-broken-door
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
        let panic = r.difference.as_ref().filter(|d| d.kind == DiffKind::Panic);
        assert!(panic.is_none(), "{name}: the engine panicked: {panic:?}");
    }
}

/// The traces that agree with C to their end, and how many commands that is.
#[rustfmt::skip]
const WHOLE: [(&str, usize); 23] = [
    ("run-fork", 19),
    ("run-smallg", 8),
    ("run-travel", 22),
    ("shop-armor", 11),
    ("shop-book", 11),
    ("shop-broken-door", 11),
    ("shop-candle", 11),
    ("shop-credit", 13),
    ("shop-health", 11),
    ("shop-potion", 11),
    ("shop-ring", 11),
    ("shop-scroll", 11),
    ("shop-sell", 13),
    ("shop-tool", 11),
    ("shop-useup-break", 10),
    ("shop-useup-read", 10),
    ("shop-wand", 11),
    ("shop-weapon", 11),
    ("temple-coaligned", 9),
    ("temple-generous", 8),
    ("temple-none", 8),
    ("temple-pious", 8),
    ("vault-croesus", 40),
];

/// Of each other trace: the commands that agree with C, what is at the first that does not (the
/// stub it entered, or a part of the difference's text), and who owns it.
#[rustfmt::skip]
const STOPS: [(&str, usize, &str, &str); 23] = [
    ("level-door-01", 0, "\"^V\"", "card L1: the levels of the key ^V"),
    ("level-door-02", 0, "\"^V\"", "card L1: the levels of the key ^V"),
    ("level-door-03", 0, "\"^V\"", "card L1: the levels of the key ^V"),
    ("level-plain-01", 0, "\"^V\"", "card L1: the levels of the key ^V"),
    ("level-plain-02", 0, "\"^V\"", "card L1: the levels of the key ^V"),
    ("level-plain-03", 0, "\"^V\"", "card L1: the levels of the key ^V"),
    ("run-bigG", 0, "src/makemon/", "M6b, card Q1: sp_lev.c nomongen, a level without random monsters"),
    ("run-shift", 0, "src/makemon/", "M6b, card Q1: sp_lev.c nomongen, a level without random monsters"),
    ("shop-dwarf", 11, "src/makemon/", "M6b, card Q1: sp_lev.c nomongen, a level without random monsters"),
    ("shop-food", 0, "src/makemon/", "M6b, card Q1: sp_lev.c nomongen, a level without random monsters"),
    ("shop-general", 8, "src/makemon/", "M6b, card Q1: sp_lev.c nomongen, a level without random monsters"),
    ("shop-giant", 19, "wipeout_text", "M7: the rubouts of an engraving"),
    ("shop-leave", 7, "src/makemon/", "M6b, card Q1: sp_lev.c nomongen, a level without random monsters"),
    ("shop-pay-leave", 8, "effects/tele.rs", "M8: the debug mode, in which every scroll of teleportation asks where"),
    ("shop-pickaxe", 5, "src/makemon/", "M6b, card Q1: sp_lev.c nomongen, a level without random monsters"),
    ("shop-striking", 7, "weffects", "M7: the wand of striking at a door"),
    ("shop-teleport", 8, "effects/tele.rs", "M8: the debug mode, in which every scroll of teleportation asks where"),
    ("shop-useup-eat", 0, "src/makemon/", "M6b, card Q1: sp_lev.c nomongen, a level without random monsters"),
    ("shop-useup-quaff", 8, "peffect_healing", "M7: the potion of healing"),
    ("shop-useup-zap", 8, "up or down", "M7: a zap downwards"),
    ("temple-cross", 8, "13 draws", "M8: the bones of the hero"),
    ("vault-fred", 29, "\"fakecorr\":[[21,3,1,2]]", "card X2: the wall modes of a trace's flags, which the loader does not read"),
    ("vault-stay", 29, "\"fakecorr\":[[21,3,1,2]]", "card X2: the wall modes of a trace's flags, which the loader does not read"),
];

/// Each of the 46 traces stops where the tables say, not before and not beyond: a card that moves
/// a stop writes the new one here.
#[test]
fn every_new_trace_replay_stops_where_a_card_owns_the_stop() {
    let mut listed: Vec<&str> = WHOLE.iter().map(|w| w.0).collect();
    listed.extend(STOPS.iter().map(|s| s.0));
    listed.sort();
    assert_eq!(names(), listed);
    let whole = WHOLE.iter().map(|&(name, agreed)| (name, agreed, None));
    let stops = STOPS
        .iter()
        .map(|&(name, agreed, at, _)| (name, agreed, Some(at)));
    let mut wrong = Vec::new();
    for (name, agreed, at) in whole.chain(stops) {
        let r = replay_turns(&oracle::load(name));
        let stop = (r.difference.as_ref())
            .map(|d| format!("{}: {}", d.stub.unwrap_or("no stub"), d.text))
            .or(r.stopped.clone());
        let holds = match (&stop, at) {
            (None, None) => r.agreed == r.played,
            (Some(stop), Some(at)) => stop.contains(at),
            _ => false,
        };
        if !holds || r.agreed != agreed {
            wrong.push(format!("{name}, {agreed} agreed: {}", r.summary()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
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

/// The world once `pred` holds after a state line of the trace, with the last `key` extension
/// (`eshk`, `epri`, `egd`) the trace's own `mon` lines gave a monster up to there, as C wrote it.
fn world_and_c_ext(
    name: &str,
    key: &str,
    pred: impl Fn(&SimulationWorld) -> bool,
) -> (SimulationWorld, u32, Value) {
    let t = oracle::load(name);
    let mut l = Loader::new(&t);
    let mut c_ext = None;
    for e in &t.events {
        l.apply_event(e);
        let TraceEvent::State { tag, text } = e else {
            continue;
        };
        if tag == "mon" {
            let line = StateLine::parse(tag, text).unwrap();
            if let Some(v) = line.fields.get(key) {
                c_ext = Some((line.words[0].parse().unwrap(), v.clone()));
            }
        }
        if c_ext.is_some() && pred(&l.world) {
            l.end_group();
            let (m_id, v) = c_ext.unwrap();
            return (l.world, m_id, v);
        }
    }
    panic!("{name}: no {key} line of C, or the condition never holds");
}

#[test]
fn a_shopkeeper_a_priestess_and_a_guard_are_written_back_as_read() {
    let has_guard = |w: &SimulationWorld| {
        w.fmon().iter().any(|id| {
            let egd = &w.arena.actors[*id].mon.egd;
            egd.as_ref().is_some_and(|e| e.fcend > 0)
        })
    };
    for (name, key) in [
        ("shop-sell", "eshk"),
        ("temple-cross", "epri"),
        ("vault-fred", "egd"),
    ] {
        // the line C wrote, not one made from the world's own fields
        let (w, m_id, c_ext) = world_and_c_ext(name, key, |w| key != "egd" || has_guard(w));
        let at = w
            .fmon()
            .into_iter()
            .find(|id| w.arena.actors[*id].mon.m_id == m_id)
            .unwrap_or_else(|| panic!("{name}: no monster {m_id}"));
        assert_eq!(
            mon_fields(&w, at)[key],
            c_ext,
            "{name}: {key} of m_id {m_id}"
        );
        let line = MonLine::from_fields(m_id, Fields::from([(key.to_string(), c_ext)]));
        // a line with the one key differs in all the others it lacks, not in this one
        let diff = mon_diff(&w, &line);
        assert!(!diff.contains(&key.to_string()), "{name}: {diff:?}");
    }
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

/// M5c X3: the chain of delayed killers (F160) and the `o_id` of the hero's coins (F197) are
/// saved, applied from a `hero` line, written back and compared.
#[test]
fn the_delayed_killers_and_the_gold_oid_are_saved_applied_written_back_and_compared() {
    let mut l = Loader::new(&oracle::load("run-travel"));
    l.apply(
        &StateLine::parse(
            "hero",
            r#"goldoid=56 dkillers=[[24,0,"cockatrice"],[28,2,"slimed"]]"#,
        )
        .unwrap(),
    );
    let w = l.world;
    assert_eq!(w.ending.gold_oid, Some(56));
    assert_eq!(w.ending.delayed_killers.len(), 2);
    assert_eq!(w.ending.delayed_killers[1].killer.name, "slimed");
    // a save keeps both
    let back: SimulationWorld = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
    assert_eq!(back.ending.gold_oid, Some(56));
    assert_eq!(back.ending.delayed_killers, w.ending.delayed_killers);
    // written back as the line wrote it, and compared
    let f = hero_fields(&back);
    assert_eq!(f["goldoid"], json!(56));
    assert_eq!(
        f["dkillers"],
        json!([[24, 0, "cockatrice"], [28, 2, "slimed"]])
    );
    assert!(hero_diff(&back, &f).is_empty());
    let mut g = f.clone();
    g.insert("goldoid".into(), json!(57));
    assert_eq!(hero_diff(&back, &g), vec!["goldoid".to_string()]);
    let mut g = f;
    g.insert("dkillers".into(), json!([]));
    assert_eq!(hero_diff(&back, &g), vec!["dkillers".to_string()]);
    // 0 is no coins
    let mut l = Loader::new(&oracle::load("run-travel"));
    l.apply(&StateLine::parse("hero", "goldoid=0").unwrap());
    assert_eq!(l.world.ending.gold_oid, None);
}

/// M5c X3: the level flags the engine has a field for are loaded and compared, and a
/// shopkeeper's bill left behind (C `bill_p == -1000`) is saved, written back and compared.
#[test]
fn the_level_flags_load_and_the_bill_left_behind_is_saved_and_compared() {
    let mut w = world_where("shop-general", |w| {
        w.level.flags.has_shop
            && w.fmon()
                .iter()
                .any(|id| w.arena.actors[*id].mon.eshk.is_some())
    });
    assert!(w.level.flags.has_shop);
    let begin = block_of(&w)
        .into_iter()
        .find(|l| l.starts_with("level begin"))
        .unwrap();
    assert!(begin.contains("\"has_shop\":1"), "{begin}");
    let mut other = w.clone();
    other.level.flags.has_vault = true;
    assert_eq!(level_diff(&w, &other), vec!["flags"]);
    // a save keeps the flags
    let back: SimulationWorld = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
    assert!(back.level.flags.has_shop);
    // the bill left behind
    let shk = w
        .arena
        .actors
        .iter()
        .find_map(|(id, a)| a.mon.eshk.is_some().then_some(id))
        .unwrap();
    assert!(!w.arena.actors[shk].mon.eshk.as_ref().unwrap().bill_left);
    w.arena.actors[shk].mon.eshk.as_mut().unwrap().bill_left = true;
    let back: SimulationWorld = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
    assert!(back.arena.actors[shk].mon.eshk.as_ref().unwrap().bill_left);
    let f = mon_fields(&back, shk);
    assert_eq!(f["eshk"]["bill_left"], json!(1));
    assert!(mon_diff(
        &back,
        &MonLine::from_fields(back.arena.actors[shk].mon.m_id, f.clone())
    )
    .is_empty());
    let mut g = f.clone();
    g.get_mut("eshk").unwrap()["bill_left"] = json!(0);
    assert_eq!(
        mon_diff(
            &back,
            &MonLine::from_fields(back.arena.actors[shk].mon.m_id, g)
        ),
        vec!["eshk".to_string()]
    );
}

//! M5a X3: the loader of monster traces (`nethacked_sim::oracle`).
//!
//! The twelve `*_replays_*` tests show how a card calls `replay_calls` for its
//! function; the stubs of X1 stand in until the card ports the function.

use std::collections::BTreeSet;

use nethacked_sim::oracle::{
    self, block_of, load_table, mon_diff, replay_calls, replay_turns, stub_call, world_from_trace,
    CallReport, DiffKind, MonLine, StateLine, Trace, TraceEvent, SKIPPED_MON_FIELDS,
};

/// The monsters of a trace's first block, each as its first line.
fn first_mons(t: &Trace) -> Vec<MonLine> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for e in &t.events {
        let TraceEvent::State { tag, text } = e else {
            break;
        };
        if tag == "mon" {
            let line = StateLine::parse(tag, text).expect("a mon line");
            let id = line.word_int(0).expect("an id") as u32;
            if seen.insert(id) {
                out.push(MonLine::from_fields(id, line.fields));
            }
        }
    }
    out
}

fn report(function: &str, trace: &str) -> CallReport {
    let t = oracle::load(trace);
    let r = replay_calls(&t, function, stub_call(function));
    println!("{trace}\n{}", r.summary());
    assert!(r.calls > 0, "{function} is not called in {trace}");
    assert_eq!(
        r.calls,
        r.agreed + r.differed.len() + r.entered_calls(),
        "every call is counted once"
    );
    r
}

#[test]
fn world_has_the_level_the_hero_and_the_monsters_in_c_order() {
    let t = oracle::load("walk-room");
    let w = world_from_trace(&t);
    let lit = w.level.lit.as_ref().expect("the light grid is filled");
    assert!(lit.iter().flatten().any(|&l| l), "a room is lit");
    for m in first_mons(&t) {
        assert_eq!(mon_diff(&w, &m), Vec::<String>::new(), "monster {}", m.m_id);
    }
}

#[test]
fn a_block_written_back_makes_the_same_block_again() {
    for name in ["walk-room", "items-wear-magic", "pet-dog", "flee-scare"] {
        let t = oracle::load(name);
        let w = world_from_trace(&t);
        let block = block_of(&w);
        let again = oracle::parse(&block.join("\n")).expect("the block parses");
        let w2 = world_from_trace(&again);
        assert_eq!(block_of(&w2), block, "{name}: the block is a fixed point");
        for m in first_mons(&t) {
            // the trace's own lines match the world (but for the skipped fields)
            assert_eq!(mon_diff(&w2, &m), Vec::<String>::new(), "{name} {}", m.m_id);
        }
    }
}

#[test]
fn mon_diff_finds_a_planted_difference_in_each_field() {
    let mut keys = BTreeSet::new();
    let mut found = 0;
    for name in ["walk-room", "items-wear-magic", "pet-dog", "makemon-mimics"] {
        let t = oracle::load(name);
        let w = world_from_trace(&t);
        for m in first_mons(&t) {
            for (key, v) in &m.fields {
                if !keys.insert(key.clone()) || matches!(key.as_str(), "species" | "mnum") {
                    continue;
                }
                let mut line = m.clone();
                let planted = match v {
                    serde_json::Value::Number(n) => (n.as_i64().unwrap() + 1).into(),
                    serde_json::Value::Array(a) if key == "minvent" => {
                        let mut a = a.clone();
                        a.push(serde_json::json!({"o_id": 9999, "otyp": 36, "quan": 1}));
                        a.into()
                    }
                    serde_json::Value::Array(_) => {
                        serde_json::json!([[1, 1], [0, 0], [0, 0], [0, 0]])
                    }
                    _ => continue,
                };
                line.fields.insert(key.clone(), planted);
                let diff = mon_diff(&w, &line);
                if SKIPPED_MON_FIELDS.contains(&key.as_str()) {
                    assert!(diff.is_empty(), "{key} is skipped: {diff:?}");
                } else {
                    assert_eq!(diff, vec![key.clone()], "{name} {} {key}", m.m_id);
                    found += 1;
                }
            }
        }
    }
    println!("{found} fields, {} keys seen", keys.len());
    assert!(found >= 20);
}

#[test]
fn mon_diff_names_a_monster_the_world_lacks() {
    let w = world_from_trace(&oracle::load("walk-room"));
    let line = MonLine::from_fields(99999, Default::default());
    assert_eq!(mon_diff(&w, &line), vec!["m_id".to_string()]);
}

// One test per function: `replay_calls(&trace, "<name>", stub_call("<name>"))`.
// A card replaces `stub_call(..)` with a closure that calls its Rust function.

#[test]
fn mfndpos_replays_over_walk_room_and_enters_its_stub() {
    let r = report("mfndpos", "walk-room");
    assert!(r.entered.contains_key("mfndpos"));
    let first = r.first_difference().expect("the stub differs");
    assert!(first.diffs.iter().any(|d| d.kind == DiffKind::Return));
}

#[test]
fn set_apparxy_replays_over_walk_room_and_agrees() {
    let r = report("set_apparxy", "walk-room");
    assert_eq!(r.agreed, r.calls, "{}", r.summary());
}

#[test]
fn m_move_replays_over_walk_room() {
    report("m_move", "walk-room");
}

#[test]
fn postmov_replays_over_walk_room() {
    report("postmov", "walk-room");
}

#[test]
fn dog_move_replays_over_pet_dog() {
    report("dog_move", "pet-dog");
}

#[test]
fn m_dowear_replays_over_items_wear() {
    report("m_dowear", "items-wear");
}

#[test]
fn mon_wield_item_replays_over_items_wield() {
    report("mon_wield_item", "items-wield");
}

#[test]
fn mpickstuff_replays_over_items_meat_corpse() {
    let r = report("mpickstuff", "items-meat-corpse");
    assert_eq!(r.agreed, r.calls, "{}", r.summary());
}

#[test]
fn onscary_replays_over_flee_elbereth_and_agrees() {
    let r = report("onscary", "flee-elbereth");
    assert_eq!(r.agreed, r.calls, "{}", r.summary());
}

#[test]
fn makemon_replays_over_makemon_mimics() {
    report("makemon", "makemon-mimics");
}

#[test]
fn newcham_replays_over_shape_chameleon() {
    report("newcham", "shape-chameleon");
}

#[test]
fn mon_arrive_replays_over_pet_stairs() {
    report("mon_arrive", "pet-stairs");
}

/// The trace of `flee-elbereth` with `edit` applied inside its first `onscary`
/// call, where the stub of `onscary` agrees; what the report says then.
fn planted(edit: impl Fn(&mut Vec<TraceEvent>, usize, usize)) -> CallReport {
    planted_after("", edit)
}

/// As `planted`, in the first call after the first event whose text starts with `after`.
fn planted_after(after: &str, edit: impl Fn(&mut Vec<TraceEvent>, usize, usize)) -> CallReport {
    let mut t = oracle::load("flee-elbereth");
    let from = t
        .events
        .iter()
        .position(|e| matches!(e, TraceEvent::State { text, .. } if text.starts_with(after)))
        .expect("an event to start from");
    let call = (from..t.events.len())
        .find(|&i| matches!(&t.events[i], TraceEvent::State { tag, text } if tag == "call" && text.starts_with("onscary ")))
        .expect("a call");
    let ret = (call..)
        .find(|&i| matches!(&t.events[i], TraceEvent::State { tag, .. } if tag == "ret"))
        .unwrap();
    edit(&mut t.events, call, ret);
    replay_calls(&t, "onscary", stub_call("onscary"))
}

fn kinds(r: &CallReport) -> BTreeSet<DiffKind> {
    let d = r
        .first_difference()
        .expect("the planted difference is found");
    d.diffs.iter().map(|d| d.kind).collect()
}

fn line(text: &str) -> TraceEvent {
    oracle::parse(text).unwrap().events.remove(0)
}

#[test]
fn a_planted_return_value_is_found() {
    let r = planted(|ev, _, ret| ev[ret] = line("ret onscary 1"));
    assert_eq!(kinds(&r), BTreeSet::from([DiffKind::Return]));
}

#[test]
fn a_planted_draw_is_found() {
    let r =
        planted(|ev, call, _| ev.insert(call + 1, line("rng rn2(5)=1 @distfleeck monmove.c:538")));
    let d = r.first_difference().expect("found");
    assert!(
        d.diffs.iter().any(|d| d.kind == DiffKind::Draw),
        "{}",
        r.summary()
    );
    assert_eq!(d.draws_agreed, 0);
}

#[test]
fn a_planted_message_is_found() {
    let r = planted(|ev, call, _| ev.insert(call + 1, line("msg You hear something.")));
    assert_eq!(kinds(&r), BTreeSet::from([DiffKind::Message]));
}

#[test]
fn a_planted_monster_field_is_found() {
    let r = planted(|ev, call, _| ev.insert(call + 1, line("mon 61 mhp=99")));
    assert_eq!(kinds(&r), BTreeSet::from([DiffKind::Mon]));
}

#[test]
fn a_planted_square_is_found() {
    let r = planted(|ev, call, _| ev.insert(call + 1, line("sq 8 5 typ=0")));
    assert_eq!(kinds(&r), BTreeSet::from([DiffKind::Square]));
}

#[test]
fn a_planted_object_is_found() {
    // object 62 on the pile of square 18,5 gets another enchantment
    let pile = r#"sq 18 5 pile=[{"o_id":62,"otyp":265,"quan":1,"spe":7,"corpsenm":73,"owt":1000,"known":1,"age":3,"timed":1},{"o_id":57,"otyp":36,"quan":1,"spe":2,"corpsenm":-1,"owt":10,"age":1},{"o_id":59,"otyp":309,"quan":1,"spe":0,"corpsenm":0,"owt":20,"known":1,"age":1}]"#;
    let r = planted_after("18 5 pile", |ev, call, _| ev.insert(call + 1, line(pile)));
    assert!(kinds(&r).contains(&DiffKind::Object), "{}", r.summary());
}

#[test]
fn a_call_inside_a_call_of_the_same_function_belongs_to_the_outer_one() {
    let r = report("mfndpos", "walk-room");
    let t = oracle::load("walk-room");
    let calls = t
        .events
        .iter()
        .filter(|e| matches!(e, TraceEvent::State { tag, text } if tag == "call" && text.starts_with("mfndpos ")))
        .count();
    assert_eq!(r.calls, calls);
}

#[test]
fn replay_turns_runs_on_every_monster_trace_without_a_panic() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle/traces");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".trace"))
        .map(|n| n.trim_end_matches(".trace").to_string())
        .collect();
    names.sort();
    let mut with_level = 0;
    for name in names {
        let t = oracle::load(&name);
        let has_block = t
            .events
            .iter()
            .any(|e| matches!(e, TraceEvent::State { tag, .. } if tag == "level"));
        if !has_block {
            continue;
        }
        with_level += 1;
        let r = replay_turns(&t);
        println!("{name}: {}", r.summary().lines().next().unwrap());
        assert!(r.agreed <= r.played && r.played <= r.commands + 1);
    }
    assert!(with_level >= 50, "{with_level} traces with a level");
}

#[test]
fn replay_turns_gives_the_first_difference_with_its_turn() {
    let r = replay_turns(&oracle::load("walk-room"));
    println!("{}", r.summary());
    let d = r
        .difference
        .as_ref()
        .expect("the order of walks is not in this tree");
    assert!(d.turn >= 1 && d.command == 0, "{d:?}");
}

#[test]
fn load_table_reads_sight_and_names() {
    let t = load_table("sight-room");
    assert!(!t.groups.is_empty());
    assert!(!t.skipped().is_empty());
    let g = &t.groups[0];
    let _ = t.world_for(g);
    let rows = oracle::SightRow::parse(&g.rows[0]).expect("a sight row");
    assert_eq!(rows.couldsee.len(), 80);
    let names = load_table("names");
    assert!(!names.groups.is_empty());
    assert!(!names.groups[0].rows.is_empty());
}

#[test]
fn the_skipped_fields_are_named() {
    let (_, skipped) = oracle::world_with_skipped(&oracle::load("walk-room"));
    assert!(skipped.contains("hero.uluck"));
    assert!(skipped.contains("level.row.seenv"));
}

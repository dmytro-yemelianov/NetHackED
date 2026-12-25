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

/// o_init.c:131-146: a shuffled ring shows the toughness, color and material of
/// the ring whose description it wears. items-meat-metal's line pairs the ring of
/// increase damage (177) with the look of 200 (iron) and 178 with 194 (silver).
#[test]
fn a_shuffled_kind_has_the_color_and_material_of_its_look() {
    use nethacked_data::{objclass, ObjIdx};
    let w = world_from_trace(&oracle::load("items-meat-metal"));
    for (kind, look) in [(177, 200), (178, 194)] {
        let (k, d) = (
            ObjIdx::from_c_otyp(kind).unwrap(),
            ObjIdx::from_c_otyp(look).unwrap(),
        );
        assert_ne!(
            objclass(k).material,
            objclass(d).material,
            "a kind that shows"
        );
        assert_eq!(w.oc_descr_idx_at(k), d);
        assert_eq!(w.oc_material_at(k), objclass(d).material);
        assert_eq!(w.oc_color_at(k), objclass(d).color);
        assert_eq!(w.oc_tough_at(k), objclass(d).tough);
    }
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
                    // C's -1 is no value for mcorpsenm: plant a species
                    serde_json::Value::Number(n) => (n.as_i64().unwrap().max(0) + 1).into(),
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
    let w = world_from_trace(&oracle::load("trap-polymorph-hero"));
    let line = MonLine::from_fields(99999, Default::default());
    assert_eq!(mon_diff(&w, &line), vec!["m_id".to_string()]);
}

// One test per function: `replay_calls(&trace, "<name>", stub_call("<name>"))`.
// A card replaces `stub_call(..)` with a closure that calls its Rust function.

#[test]
fn mfndpos_replays_over_walk_room_and_agrees() {
    let r = report("mfndpos", "walk-room");
    assert_eq!(r.agreed, r.calls, "{}", r.summary());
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
    assert!(r.differed.is_empty(), "{}", r.summary());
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

/// The trace of `walk-room` (no monster is scared there, so `onscary`
/// agrees everywhere) with `edit` applied inside its first `onscary` call; what the
/// report says then.
fn planted(edit: impl Fn(&mut Vec<TraceEvent>, usize, usize)) -> CallReport {
    planted_after("", edit)
}

/// As `planted`, in the first call after the first event whose text starts with `after`.
fn planted_after(after: &str, edit: impl Fn(&mut Vec<TraceEvent>, usize, usize)) -> CallReport {
    let mut t = oracle::load("walk-room");
    let from = t
        .events
        .iter()
        .position(|e| matches!(e, TraceEvent::State { text, .. } if text.starts_with(after)))
        .expect("an event to start from");
    let ret_of = |t: &Trace, call: usize| {
        (call..)
            .find(|&i| matches!(&t.events[i], TraceEvent::State { tag, .. } if tag == "ret"))
            .unwrap()
    };
    // a call C answered 0, as the stub does: the planted difference is the only one
    let call = (from..t.events.len())
        .find(|&i| {
            matches!(&t.events[i], TraceEvent::State { tag, text } if tag == "call" && text.starts_with("onscary "))
                && matches!(&t.events[ret_of(&t, i)], TraceEvent::State { text, .. } if text == "onscary 0")
        })
        .expect("a call");
    let ret = ret_of(&t, call);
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
    let id = first_mons(&oracle::load("walk-room"))[0].m_id;
    let r = planted(|ev, call, _| ev.insert(call + 1, line(&format!("mon {id} mhp=99"))));
    assert_eq!(kinds(&r), BTreeSet::from([DiffKind::Mon]));
}

#[test]
fn a_planted_square_is_found() {
    let r = planted(|ev, call, _| ev.insert(call + 1, line("sq 8 5 typ=0")));
    assert_eq!(kinds(&r), BTreeSet::from([DiffKind::Square]));
}

#[test]
fn a_planted_object_is_found() {
    // the first pile the trace has gets another enchantment
    let t = oracle::load("walk-room");
    let text = t
        .events
        .iter()
        .find_map(|e| match e {
            TraceEvent::State { tag, text } if tag == "sq" && text.contains("pile=[{") => {
                Some(text.clone())
            }
            _ => None,
        })
        .expect("a square with a pile");
    let after = format!("{} pile", text.split(" pile").next().unwrap());
    let at = text.find("\"spe\":").unwrap() + 6;
    let end = at + text[at..].find([',', '}']).unwrap();
    let spe: i64 = text[at..end].parse().unwrap();
    let pile = format!("sq {}{}{}", &text[..at], spe + 5, &text[end..]);
    let r = planted_after(&after, |ev, call, _| ev.insert(call + 1, line(&pile)));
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
    assert!(with_level > 0, "no trace with a level");
}

#[test]
fn replay_turns_gives_the_first_difference_with_its_turn() {
    // she dies of the third drink, and the engine leaves no bones (M8)
    let trace = oracle::load("sink-drink-2");
    let r = replay_turns(&trace);
    println!("{}", r.summary());
    let d = r.difference.as_ref().expect("no bones in this tree");
    let start = world_from_trace(&trace).scheduler.turn as i64;
    assert_eq!((d.command, d.turn), (2, start + 2), "{d:?}");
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

// The hero's properties (C `u.uprops[]`).

#[test]
fn the_numbers_of_the_engines_props_are_those_of_prop_h() {
    use nethacked_data::Prop;
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../NetHack-5.0.0/include/prop.h"
    );
    let Ok(text) = std::fs::read_to_string(path) else {
        return; // the C tree is not here
    };
    let body = text.split("enum prop_types {").nth(1).expect("the enum");
    let body = body.split("LAST_PROP").next().unwrap();
    let mut n = 0;
    let mut numbers = Vec::new();
    for entry in body
        .lines()
        .filter_map(|l| l.split("/*").next()?.trim().strip_suffix(','))
    {
        n = match entry.split_once('=') {
            Some((_, v)) => v.trim().parse().expect("a number"),
            None => n + 1,
        };
        numbers.push(n);
    }
    let engine: Vec<u8> = Prop::ALL.iter().map(|p| *p as u8).collect();
    assert_eq!(engine, numbers.iter().map(|n| *n as u8).collect::<Vec<_>>());
    assert!(numbers.iter().all(|n| Prop::from_c(*n as u8).is_some()));
}

#[test]
fn the_invisible_and_displaced_hero_of_walk_unseen_answers_so() {
    let t = oracle::load("walk-unseen");
    let mut l = oracle::Loader::new(&t);
    let (mut invis, mut displaced) = (false, false);
    for e in &t.events {
        l.apply_event(e);
        invis |= l.world.invis() && !l.world.displaced();
        displaced |= l.world.displaced();
    }
    assert!(invis, "an invisible hero");
    assert!(displaced, "a displaced hero");
}

#[test]
fn a_blind_row_of_the_sight_table_gives_a_blind_hero() {
    for name in ["sight-room", "sight-dark", "sight-maze"] {
        let table = load_table(name);
        let mut blind = 0;
        for g in &table.groups {
            let cond = g.fields.get("cond").and_then(|v| v.as_str()).unwrap_or("");
            let w = table.world_for(g);
            assert_eq!(
                w.blind(),
                cond == "blind",
                "{name} group {} ({cond})",
                g.label
            );
            blind += usize::from(w.blind());
        }
        assert!(blind > 0, "{name} has a blind group");
    }
}

#[test]
fn a_planted_property_is_found_and_a_missing_one_is_zero() {
    let r = planted(|ev, call, _| ev.insert(call + 1, line("hero props=[[44,0,0,1]]")));
    let d = r.first_difference().expect("found");
    assert!(
        d.diffs
            .iter()
            .any(|d| d.kind == DiffKind::Hero && d.text.contains("props[44]")),
        "{}",
        r.summary()
    );
    // a property that is not in the list becomes zero
    let t = oracle::parse(concat!(
        "# role: Valkyrie\n# align: neutral\n",
        "hero props=[[44,0,0,1],[41,0,0,3]]\n",
        "hero props=[[41,0,0,3]]\n"
    ))
    .unwrap();
    let mut l = oracle::Loader::new(&t);
    for e in &t.events {
        l.apply_event(e);
    }
    assert!(l.world.displaced());
    assert_eq!(l.world.uprop(nethacked_data::Prop::Conflict).intrinsic, 0);
}

#[test]
fn the_held_hero_fields_are_not_in_the_skipped_lists() {
    for held in [
        "props",
        "align",
        "role",
        "race",
        "ac",
        "uhs",
        "usleep",
        "usteed",
        "debug_mongen",
        "in_mklev",
    ] {
        assert!(!oracle::SKIPPED_HERO_FIELDS.contains(&held), "{held}");
    }
}

// State the engine has a place for.

#[test]
fn the_rooms_of_a_level_are_held() {
    use nethacked_dungeon::room::RoomType;
    let t = oracle::load("pet-stairs");
    let mut l = oracle::Loader::new(&t);
    let mut most = 0;
    for e in &t.events {
        l.apply_event(e);
        most = most.max(l.world.level.rooms.len());
    }
    assert!(most >= 1, "{most} rooms");
    let first = &l.world.level.rooms;
    assert!(first.iter().any(|r| r.room_type == RoomType::Normal));
    let block = block_of(&l.world);
    assert!(block.iter().any(|b| b.starts_with("level room 0 ")));
    assert!(block[0].contains(&format!("nroom={}", l.world.level.rooms.len())));
}

#[test]
fn a_monster_on_no_level_waits_in_migrating_mons_with_its_pack() {
    let t = oracle::load("pet-stairs");
    let mut seen = 0;
    let r = replay_calls(&t, "mon_arrive", |w, a| {
        let m_id = a.m_id.expect("the monster");
        assert!(oracle::mon_by_id(w, m_id).is_none(), "it is on no level");
        assert!(
            w.migrating.iter().any(|m| m.actor.mon.m_id == m_id),
            "it migrates"
        );
        seen += 1;
        stub_call("mon_arrive")(w, a)
    });
    assert_eq!(seen, r.calls);
}

#[test]
fn an_artifact_keeps_its_number() {
    let t = oracle::load("makemon-all");
    // the first artifact any line of the trace names
    let number = t
        .events
        .iter()
        .find_map(|e| match e {
            TraceEvent::State { text, .. } => text.split("\"oartifact\":").nth(1).map(|r| {
                r.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
            }),
            _ => None,
        })
        .expect("the trace has an artifact");
    let mut l = oracle::Loader::new(&t);
    for e in &t.events {
        l.apply_event(e);
    }
    let block = block_of(&l.world).join("\n");
    assert!(
        block.contains(&format!("\"oartifact\":{number}")),
        "artifact {number} is kept"
    );
}

// A field that a later line does not list has not changed.

#[test]
fn a_pack_line_without_mw_keeps_the_weapon_in_the_monsters_hand() {
    // in every trace that has such a line, for any monster
    let mut checked = 0;
    for name in [
        "items-wear-mithril",
        "items-wield-throw",
        "items-search",
        "items-wear-magic",
        "walk-ranged",
        "walk-boulder",
        "makemon-all",
    ] {
        let t = oracle::load(name);
        let mut l = oracle::Loader::new(&t);
        let hand = |l: &oracle::Loader, m: u32| {
            let id = l.actor(m)?;
            let w = l.world.arena.actors[id].mon.mw?;
            Some(l.world.arena.items[w].obj.o_id)
        };
        for e in &t.events {
            let m = match e {
                TraceEvent::State { tag, text }
                    if tag == "mon" && text.contains("minvent=") && !text.contains("mw=") =>
                {
                    text.split(' ').next().and_then(|w| w.parse::<u32>().ok())
                }
                _ => None,
            };
            let before = m.and_then(|m| hand(&l, m));
            l.apply_event(e);
            if let (Some(m), Some(o_id)) = (m, before) {
                assert_eq!(hand(&l, m), Some(o_id), "{name}: {e:?}");
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "a trace has such a line");
}

#[test]
fn a_hero_pack_line_leaves_the_slots_on_the_items_of_the_new_pack() {
    use nethacked_data::WornMask;
    let t = oracle::load("walk-unseen");
    let mut l = oracle::Loader::new(&t);
    let mut packs = 0;
    for e in &t.events {
        let before = l
            .world
            .worn()
            .slot(WornMask::W_WEP)
            .map(|i| l.world.arena.items[i].obj.o_id);
        l.apply_event(e);
        if matches!(e, TraceEvent::State { tag, text } if tag == "hero" && text.contains("pack=")) {
            packs += 1;
            let sword = l
                .world
                .worn()
                .slot(WornMask::W_WEP)
                .expect("the wielded weapon");
            // the wielded item of the pack the line gave (owornmask has W_WEP)
            let TraceEvent::State { text, .. } = e else {
                unreachable!()
            };
            let pack = text.split("pack=").nth(1).unwrap();
            let wep = format!("\"owornmask\":{}", WornMask::W_WEP.bits());
            let item = pack
                .split("{\"o_id\":")
                .skip(1)
                .find(|i| i.contains(&wep))
                .expect("a wielded item");
            let o_id: u32 = item.split(',').next().unwrap().parse().unwrap();
            assert_eq!(l.world.arena.items[sword].obj.o_id, o_id);
            let carried = l.world.arena.items_carried_by(l.world.player_id);
            assert!(
                carried.contains(&sword),
                "the slot holds an item of the pack"
            );
            if let Some(id) = before {
                assert_eq!(l.world.arena.items[sword].obj.o_id, id);
            }
        }
    }
    assert!(packs > 0, "the trace has a hero pack line");
}

// replay_turns starts from the world before the command.

/// The trace of a world's block followed by `tail`.
fn block_then(name: &str, tail: &[&str]) -> Trace {
    let mut text = block_of(&world_from_trace(&oracle::load(name)));
    text.extend(tail.iter().map(|s| s.to_string()));
    oracle::parse(&text.join("\n")).expect("a trace")
}

#[test]
fn the_first_command_starts_from_the_world_before_it() {
    // the lines after `cmd key s` are what the command changed
    let t = block_then("walk-room", &["cmd key s", "hero moves=2"]);
    let r = replay_turns(&t);
    let first = r.difference.as_ref().expect("the world does not agree");
    let start = world_from_trace(&t).scheduler.turn;
    assert_eq!(first.turn, start as i64, "{}", r.summary());
    assert_eq!(first.command, 0);
}

#[test]
fn the_draws_of_a_setup_command_are_not_the_next_commands() {
    let t = block_then(
        "walk-room",
        &[
            "cmd mkmon 0 2 1 10",
            "rng rn2(5)=1 @leak_marker a.c:1",
            "rng rn2(5)=1 @leak_marker a.c:1",
            "msg leaked message",
            "cmd key s",
            "rng rn2(70)=1 @search_marker a.c:2",
            "hero moves=2",
        ],
    );
    let r = replay_turns(&t);
    let text = r.summary();
    assert!(!text.contains("leak_marker"), "{text}");
    assert!(!text.contains("leaked message"), "{text}");
}

// An object Rust takes away or makes without an id is a difference.

#[test]
fn a_floor_object_moved_to_limbo_is_a_difference() {
    use nethacked_arena::ItemLocation;
    let t = oracle::load("flee-elbereth");
    let mut mutated = 0;
    let r = replay_calls(&t, "onscary", |w, a| {
        let floor: Vec<_> = (w.arena.items.iter())
            .filter(|(_, i)| matches!(i.location, ItemLocation::Floor(_)))
            .map(|(id, _)| id)
            .collect();
        mutated += usize::from(!floor.is_empty());
        for id in floor {
            w.arena.items[id].location = ItemLocation::Limbo;
        }
        stub_call("onscary")(w, a)
    });
    assert!(mutated > 0, "the trace has floor objects");
    assert!(r.calls - r.agreed >= mutated, "{}", r.summary());
}

#[test]
fn an_object_made_without_an_id_is_a_difference_on_the_floor_and_in_a_pack() {
    use nethacked_arena::ItemLocation;
    for in_pack in [false, true] {
        let t = oracle::load("flee-elbereth");
        let r = replay_calls(&t, "onscary", |w, a| {
            let model = w.arena.items.iter().next().map(|(_, i)| i.clone());
            let mut rec = model.expect("an object in the world");
            rec.obj.o_id = 0;
            rec.location = match (in_pack, a.mon) {
                (true, Some(m)) => ItemLocation::CarriedBy(m),
                _ => ItemLocation::Floor(w.hero_coord()),
            };
            w.arena.spawn_item(rec);
            stub_call("onscary")(w, a)
        });
        assert_eq!(r.agreed, 0, "pack {in_pack}: {}", r.summary());
    }
}

// A trap's `seen` and an engraving's `type`, and the trap types of the engine.

/// A world with one lit room square carrying `extra` on a `sq` line.
fn world_with_sq(extra: &str) -> nethacked_sim::SimulationWorld {
    let text = format!("level begin depth=1 cols=80 rows=21 nroom=0 flags={{}}\nsq 5 5 typ=25 flags=0 lit=1 {extra}");
    world_from_trace(&oracle::parse(&text).expect("lines"))
}

fn sq_fields_of(text: &str) -> oracle::Fields {
    let line = StateLine::parse("sq", &format!("5 5 {text}")).expect("a line");
    line.fields
}

#[test]
fn a_trap_seen_or_not_and_an_engravings_type_are_compared() {
    use nethacked_types::Coord;
    let c = Coord::new_unchecked(5, 5);
    let w = world_with_sq(r#"trap={"ttyp":11,"seen":0}"#);
    let mut want = sq_fields_of(r#"typ=25 flags=0 lit=1 trap={"ttyp":11,"seen":1}"#);
    assert_eq!(oracle::sq_diff(&w, c, &want), vec!["trap".to_string()]);
    want = sq_fields_of(r#"typ=25 flags=0 lit=1 trap={"ttyp":11,"seen":0}"#);
    assert!(oracle::sq_diff(&w, c, &want).is_empty());
    let w = world_with_sq(r#"engr={"text":"x","type":1}"#);
    let want = sq_fields_of(r#"typ=25 flags=0 lit=1 engr={"text":"x","type":3}"#);
    assert_eq!(oracle::sq_diff(&w, c, &want), vec!["engr".to_string()]);
}

#[test]
fn sleeping_gas_and_polymorph_traps_are_placed() {
    use nethacked_types::{Coord, TrapType};
    for (ttyp, kind) in [(8, TrapType::SleepingGas), (22, TrapType::Polymorph)] {
        let w = world_with_sq(&format!(r#"trap={{"ttyp":{ttyp},"seen":0}}"#));
        let t = w
            .level
            .traps
            .get(&Coord::new_unchecked(5, 5))
            .expect("the trap is placed");
        assert_eq!(t.trap_type, kind);
    }
}

// A monster's sex and a missing corpse species.

#[test]
fn female_zero_is_male_and_a_later_line_changes_the_sex() {
    use nethacked_arena::ActorSex;
    let t = oracle::load("pet-dog");
    let w = world_from_trace(&t);
    let mut checked = 0;
    for m in first_mons(&t) {
        let a = (w.arena.actors.iter())
            .find(|(_, a)| a.mon.m_id == m.m_id)
            .expect("the monster")
            .1;
        let female = m.fields.get("female").and_then(|v| v.as_i64()).unwrap_or(0) != 0;
        match a.sex {
            None => {} // a neuter species
            Some(sex) => {
                assert_eq!(sex == ActorSex::Female, female, "monster {}", m.m_id);
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "a monster with a sex");
}

#[test]
fn a_corpse_species_of_minus_one_is_no_value() {
    let t = oracle::load("pet-dog");
    let w = world_from_trace(&t);
    let mut seen = 0;
    for m in first_mons(&t) {
        if m.fields.get("mcorpsenm").and_then(|v| v.as_i64()) == Some(-1) {
            let a = (w.arena.actors.iter())
                .find(|(_, a)| a.mon.m_id == m.m_id)
                .expect("the monster")
                .1;
            assert_eq!(a.mon.mcorpsenm, None);
            assert!(mon_diff(&w, &m).is_empty());
            seen += 1;
        }
    }
    assert!(seen > 0, "a monster with mcorpsenm -1");
}

#[test]
fn a_later_female_line_changes_the_sex_both_ways() {
    use nethacked_arena::ActorSex;
    let t = oracle::load("pet-dog");
    let mut l = oracle::Loader::new(&t);
    for e in t
        .events
        .iter()
        .skip_while(|e| !matches!(e, TraceEvent::State { tag, .. } if tag == "level"))
    {
        if l.apply_event(e).is_none() {
            break;
        }
    }
    let (id, aid) = first_mons(&t)
        .iter()
        .find_map(|m| {
            l.actor(m.m_id)
                .filter(|a| l.world.arena.actors[*a].sex.is_some())
                .map(|a| (m.m_id, a))
        })
        .expect("a monster with a sex");
    for (text, want) in [("female=1", ActorSex::Female), ("female=0", ActorSex::Male)] {
        l.apply_event(&line(&format!("mon {id} {text}")));
        assert_eq!(l.world.arena.actors[aid].sex, Some(want), "{text}");
    }
}

#[test]
fn a_dead_monster_leaves_its_square_until_it_is_gone() {
    let t = oracle::load("pet-dog");
    let mut l = oracle::Loader::new(&t);
    for e in t
        .events
        .iter()
        .skip_while(|e| !matches!(e, TraceEvent::State { tag, .. } if tag == "level"))
    {
        if l.apply_event(e).is_none() {
            break;
        }
    }
    let m = first_mons(&t)
        .into_iter()
        .find(|m| l.actor(m.m_id).is_some())
        .expect("a monster");
    let aid = l.actor(m.m_id).unwrap();
    let at = l.world.arena.actors[aid].coord;
    assert!(l.world.actor_at(at).is_some());
    l.apply_event(&line(&format!("mon {} mhp=0 mstate=2", m.m_id)));
    assert!(l.world.arena.actors[aid].is_dead);
    assert!(
        l.world.actor_at(at).is_none(),
        "a dead monster does not block its square"
    );
    l.apply_event(&line(&format!("mon {} mhp=5", m.m_id)));
    assert!(!l.world.arena.actors[aid].is_dead);
}

// The audit: every field a line applies is compared, or it is in a skipped list.

/// A value that differs from `v` in the same shape.
fn changed(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::{json, Value};
    match v {
        Value::Number(n) => (n.as_i64().unwrap_or(0).max(0) + 1).into(),
        Value::String(s) => format!("{s}zz").into(),
        Value::Array(a) => {
            let mut a = a.clone();
            a.push(match a.first() {
                Some(Value::Array(_)) => json!([5, 1, 1, 1]),
                Some(Value::Object(_)) => json!({"o_id": 9_999_001, "otyp": 36, "quan": 1}),
                _ => json!(1),
            });
            a.into()
        }
        other => other.clone(),
    }
}

/// The first state line of the trace with this tag (and `must` in its text), as parsed.
fn first_line(t: &Trace, tag: &str, must: &str) -> (String, StateLine) {
    t.events
        .iter()
        .find_map(|e| match e {
            TraceEvent::State { tag: g, text } if g == tag && text.contains(must) => {
                Some((text.clone(), StateLine::parse(tag, text).expect("a line")))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no {tag} line with {must}"))
}

/// What the first onscary call of flee-elbereth reports when `text` is planted inside it, over a world that `base` (a whole line) has given both worlds.
fn plant_over(base: &str, text: &str) -> BTreeSet<DiffKind> {
    let r = planted(|ev, call, _| {
        ev.insert(call, line(base));
        ev.insert(call + 2, line(text));
    });
    r.first_difference()
        .map(|d| d.diffs.iter().map(|d| d.kind).collect())
        .unwrap_or_default()
}

fn with_key(head: &str, key: &str, v: &serde_json::Value) -> String {
    format!("{head} {key}={v}")
}

#[test]
fn every_field_of_a_hero_and_a_vitals_line_is_compared_or_skipped() {
    let t = oracle::load("flee-elbereth");
    let skipped: Vec<&str> = oracle::SKIPPED_HERO_FIELDS.to_vec();
    for (tag, kind) in [("hero", DiffKind::Hero), ("vitals", DiffKind::Vitals)] {
        let (text, l) = first_line(&t, tag, "");
        let head = if tag == "vitals" {
            text.split(' ').next().unwrap()
        } else {
            ""
        };
        let base = format!("{tag} {text}");
        for (key, v) in &l.fields {
            // role and race are species numbers of C: another one that is a role or a race
            let other = match key.as_str() {
                "race" => Some(nethacked_data::MonsterSpeciesId::ELF.0),
                "role" => Some(nethacked_data::MonsterSpeciesId::HEALER.0),
                _ => None,
            };
            let mut new = other.map_or_else(|| changed(v), |o| o.into());
            if key == "track" {
                new = serde_json::json!([[3, 4], [0, 0], [0, 0], [0, 0]]);
            }
            let planted = format!("{tag} {}", with_key(head, key, &new));
            let kinds = plant_over(&base, &planted);
            let known_skipped = skipped.contains(&key.as_str())
                || ["qexpelled", "udemigod", "verbose"].contains(&key.as_str());
            if known_skipped {
                assert!(!kinds.contains(&kind), "{tag} {key} is skipped");
            } else {
                assert!(
                    kinds.contains(&kind),
                    "{tag} {key} is neither compared nor skipped"
                );
            }
        }
    }
}

#[test]
fn every_field_of_a_square_and_of_its_objects_is_compared_or_skipped() {
    let t = oracle::load("flee-elbereth");
    let (text, sq) = first_line(&t, "sq", "pile=[{");
    let head: String = text.split(' ').take(2).collect::<Vec<_>>().join(" ");
    let base = format!("sq {text}");
    for (key, v) in &sq.fields {
        let kinds = plant_over(&base, &format!("sq {}", with_key(&head, key, &changed(v))));
        assert!(
            !kinds.is_empty(),
            "sq {key} is neither compared nor skipped"
        );
    }
    // each field of the objects of a pile
    let pile = sq.fields["pile"].clone();
    for (key, v) in pile[0].as_object().unwrap() {
        let mut p = pile.clone();
        p[0][key] = changed(v);
        let kinds = plant_over(&base, &format!("sq {}", with_key(&head, "pile", &p)));
        if oracle::SKIPPED_OBJ_FIELDS.contains(&key.as_str()) {
            assert!(kinds.is_empty(), "object {key} is skipped: {kinds:?}");
        } else {
            assert!(
                !kinds.is_empty(),
                "object {key} is neither compared nor skipped"
            );
        }
    }
}

#[test]
fn every_field_of_a_trap_and_an_engraving_is_compared_or_skipped() {
    let trap = serde_json::json!({"ttyp": 11, "seen": 0, "once": 0, "madeby_u": 0, "dnum": 0, "dlevel": 1, "launch": [0, 0]});
    let engr = serde_json::json!({"text": "Elbereth", "type": 1, "guardobjects": 0, "nowipeout": 0, "time": 5});
    for (key, whole, skipped) in [
        ("trap", &trap, [].as_slice()),
        (
            "engr",
            &engr,
            ["guardobjects", "nowipeout", "time"].as_slice(),
        ),
    ] {
        let base = format!("sq 12 5 {key}={whole}");
        for (field, v) in whole.as_object().unwrap() {
            let mut p = whole.clone();
            p[field] = changed(v);
            let kinds = plant_over(&base, &format!("sq 12 5 {key}={p}"));
            assert_eq!(
                kinds.contains(&DiffKind::Square),
                !skipped.contains(&field.as_str()),
                "{key} {field}"
            );
        }
    }
}

#[test]
fn every_field_of_a_monsters_objects_is_compared_or_skipped() {
    let mut seen = 0;
    for name in ["items-wear-magic", "pet-dog", "makemon-all"] {
        let t = oracle::load(name);
        let w = world_from_trace(&t);
        for m in first_mons(&t) {
            let Some(pack) = m.fields.get("minvent").and_then(|v| v.as_array()) else {
                continue;
            };
            let Some(first) = pack.first().and_then(|o| o.as_object()) else {
                continue;
            };
            for (key, v) in first {
                // corpsenm of an object without a species is a named gap, not a field
                if key == "corpsenm" {
                    continue;
                }
                let mut p = pack.clone();
                p[0][key] = changed(v);
                let mut l = m.clone();
                l.fields.insert("minvent".into(), p.into());
                let diff = mon_diff(&w, &l);
                if oracle::SKIPPED_OBJ_FIELDS.contains(&key.as_str()) {
                    assert!(diff.is_empty(), "{name}: object {key} is skipped: {diff:?}");
                } else {
                    assert!(
                        !diff.is_empty(),
                        "{name}: object {key} is neither compared nor skipped"
                    );
                    seen += 1;
                }
            }
        }
    }
    assert!(seen > 0, "a monster with a pack");
}

#[test]
fn the_rooms_stairs_and_teleport_ban_of_a_level_are_compared() {
    let t = oracle::load("pet-stairs");
    let (text, room) = first_line(&t, "level", "room 0 ");
    let _ = room;
    let base = format!("level {text}");
    // the same room with another extent, and another stair, inside a call
    let moved = text.replacen("lx=", "lx=1", 1);
    let kinds = plant_over(&base, &format!("level {moved}"));
    assert!(kinds.contains(&DiffKind::Square), "a room that differs");
    let (stair, _) = first_line(&t, "level", "stair");
    // the same stair one square to the right
    let x: u32 = stair["stair ".len()..]
        .split(',')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let moved = stair.replacen(&format!("stair {x},"), &format!("stair {},", x + 1), 1);
    let kinds = plant_over(&format!("level {stair}"), &format!("level {moved}"));
    assert!(kinds.contains(&DiffKind::Square), "a stair that differs");
}

/// O6: the `level looks` line sets the shuffled descriptions and nothing else.
#[test]
fn level_looks_gives_the_descriptions_of_the_trace() {
    use nethacked_data::ObjIdx;
    let mut t = oracle::load("flee-elbereth");
    // the trace's own looks go; the planted ones take their place
    t.events.retain(|e| !matches!(e, TraceEvent::State { tag, text } if tag == "level" && text.starts_with("looks")));
    let begin = t
        .events
        .iter()
        .position(|e| matches!(e, TraceEvent::State { tag, text } if tag == "level" && text.starts_with("begin")))
        .expect("a level begin");
    t.events.insert(
        begin + 1,
        line("level looks 97:99 99:97 146:148 148:149 149:146"),
    );
    let w = world_from_trace(&t);
    let d = |i: u16| w.oc_descr_idx_at(ObjIdx::from_c_otyp(i).unwrap()).c_otyp();
    assert_eq!(
        [d(97), d(99), d(146), d(148), d(149)],
        [99, 97, 148, 149, 146]
    );
    assert_eq!(
        [d(98), d(100), d(150)],
        [98, 100, 150],
        "the others have their own"
    );
    let block = block_of(&w);
    assert!(
        block.contains(&"level looks 97:99 99:97 146:148 148:149 149:146".to_string()),
        "the block writes the looks again"
    );
    let again = oracle::parse(&block.join("\n")).expect("the block parses");
    assert_eq!(block_of(&world_from_trace(&again)), block);
}

// C: include/mkroom.h:66 SHOPBASE, mkroom.c:203 `SHOPBASE + i`: rtype 14 is
// the general store, and `in_rooms(x, y, SHOPBASE)` finds it (hack.c:3505)
#[test]
fn a_general_store_loads_as_a_shop() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle/traces");
    let text = std::fs::read_to_string(format!("{dir}/pet-crowd.trace")).expect("the trace");
    let lines: Vec<&str> = text.lines().collect();
    let begins: Vec<usize> = (0..lines.len())
        .filter(|i| lines[*i].starts_with("level begin"))
        .collect();
    // its second level, whose room 7 is an armor shop, made a general store
    let store = "level room 7 rtype=14 ";
    let block: Vec<String> = lines[..begins[0]]
        .iter()
        .chain(&lines[begins[1]..])
        .map(|l| l.replace("level room 7 rtype=15 ", store))
        .collect();
    let t = oracle::parse(&block.join("\n")).expect("the block parses");
    let w = world_from_trace(&t);
    assert_eq!(
        w.level.rooms[7].room_type,
        nethacked_dungeon::RoomType::Shop
    );
    let lines = block_of(&w);
    let room = lines
        .iter()
        .find(|l| l.contains("room 7 "))
        .expect("room 7");
    assert!(room.contains(" rtype=14"), "{room}");
}

/// dog.c:448 `mon_arrive`: the kit's line after a call is whole. It replaces the line of
/// the monster off the level; a field it leaves out is 0, not the old value.
#[test]
fn a_line_after_a_call_replaces_the_line_off_the_level() {
    let mut l = oracle::Loader::new(&oracle::load("walk-room"));
    let head = "16 mnum=16 species=16 cham=-1 x=14 y=5 mhp=6 mhpmax=6 m_lev=1 mcansee=1 mcanmove=1";
    let off = StateLine::parse("mon", &format!("99 {head} mstate=4 offlevel=1")).unwrap();
    l.apply(&off);
    assert!(l.actor(99).is_none(), "off the level");
    l.apply(&StateLine::parse("mon", &format!("99 {head}")).unwrap());
    let aid = l.actor(99).expect("arrived");
    let w = &l.world;
    assert!(!oracle::mon_fields(w, aid).contains_key("mstate"));
}

// C mkobj.c place_object: `fobj` is newest first; the trace writes the piles
// in rows, and dog_goal (dogmove.c:527) rates the floor in fobj's order
#[test]
fn the_floor_of_a_trace_is_newest_first() {
    let w = world_from_trace(&oracle::load("items-eat-mimic"));
    let mut floor: Vec<_> = (w.arena.items.iter())
        .filter(|(_, i)| matches!(i.location, nethacked_arena::ItemLocation::Floor(_)))
        .map(|(_, i)| (i.link, i.obj.o_id))
        .collect();
    floor.sort_by_key(|(link, _)| std::cmp::Reverse(*link));
    let ids: Vec<u32> = floor.iter().map(|(_, o_id)| *o_id).collect();
    assert_eq!(&ids[..4], &[126, 124, 122, 120], "{ids:?}");
    assert!(ids.windows(2).all(|p| p[0] > p[1]), "{ids:?}");
}

// C mkobj.c:1418-1422 start_corpse_timeout: the troll corpse of the trace
// was made with a revive timer, which ran out in the turn of moves 3
#[test]
fn a_troll_corpse_that_rises_in_the_trace_has_its_revive_timer() {
    use nethacked_sim::{ObjectTimerKind, ObjectTimerTarget};
    let w = world_from_trace(&oracle::load("items-meat-corpse"));
    let troll = (w.arena.items.iter())
        .find(|(_, i)| i.obj.o_id == 75)
        .map(|(id, _)| id)
        .expect("the troll corpse");
    let timers = w.object_timers.entries();
    let revive = timers
        .iter()
        .find(|t| t.target == ObjectTimerTarget::Active(troll));
    let revive = revive.expect("a timer on the troll corpse");
    assert_eq!(revive.kind, ObjectTimerKind::ReviveMonster);
    assert_eq!(revive.due, 3);
}

/// orcforms.h `orc_hero_forms`, and obj.h `#define leashmon corpsenm`: the
/// `@forms` fields are applied, bound to monsters and objects that come
/// after their line, and compared.
#[test]
fn the_fields_of_forms_steeds_and_tools_are_applied_and_compared() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/oracle/traces/h1-bite.trace"
    );
    let stored = std::fs::read_to_string(path).expect("the trace");
    let forms = concat!(
        " unweapon=1 ucreamed=7 ugallop=11 hitmon=49 snickersnee_turn=3 hero_seq=9",
        " stethoscope_seq=17 bcrestriction=2 trapinfo={\"tobj\":50,\"tx\":4,\"ty\":5,",
        "\"time_needed\":6,\"force_bungle\":1} pack=[{\"o_id\":50,\"otyp\":236,",
        "\"quan\":1,\"owt\":12,\"corpsenm\":49,\"leashmon\":49,\"invlet\":97}]"
    );
    // the recorded hero lines have these fields themselves: take them out
    let ours_to_set = |t: &str| {
        forms.split(' ').any(|f| {
            f.split_once('=')
                .is_some_and(|(n, _)| n != "pack" && t.starts_with(&format!("{n}=")))
        })
    };
    let stripped: Vec<String> = stored
        .lines()
        .map(|line| {
            let kept = line
                .split(' ')
                .filter(|t| !line.starts_with("hero ") || !ours_to_set(t));
            kept.collect::<Vec<_>>().join(" ")
        })
        .collect();
    let text = stripped.join("\n").replacen(" pack=[]", forms, 1);
    let t = oracle::parse(&text).expect("a trace");
    let hero = t.events.iter().find_map(|e| match e {
        TraceEvent::State { tag, text } if tag == "hero" => Some(StateLine::parse(tag, text)),
        _ => None,
    });
    let want = hero.expect("a hero line").expect("it parses").fields;
    let mut w = world_from_trace(&t);
    let ours = |w: &_| {
        let names = forms.split(' ').filter_map(|f| f.split_once('='));
        let names: BTreeSet<&str> = names.map(|f| f.0).collect();
        let diff = oracle::hero_diff(w, &want);
        let hers = |d: &String| names.iter().any(|n| d.starts_with(n));
        diff.into_iter().filter(hers).collect::<Vec<_>>()
    };
    assert_eq!(ours(&w), Vec::<String>::new());
    assert_eq!(w.marks.trapinfo.time_needed, 6);
    assert!(w.marks.trapinfo.tobj.is_some() && w.marks.polearm_hitmon.is_some());
    w.marks = Default::default();
    (w.plight.ucreamed, w.hero.ugallop) = (0, 0);
    let all = [
        "unweapon",
        "ucreamed",
        "ugallop",
        "hitmon",
        "snickersnee_turn",
        "hero_seq",
        "stethoscope_seq",
        "bcrestriction",
        "trapinfo",
    ];
    let got = ours(&w);
    assert!(all.iter().all(|n| got.iter().any(|g| g == n)), "{got:?}");
}

//! M5b X2: the loader of attack traces. The state fields O7 added are written back
//! as the trace has them; a planted difference in each is found; every row of
//! `mhitm` loads. `replay_calls` and `replay_mhitm` each have an example.

use nethacked_sim::mhitm_ad::MhitmData;
use nethacked_sim::oracle::{
    self, hero_diff, load_mhitm_table, mon_diff, replay_calls, replay_mhitm, sq_diff,
    world_with_skipped, CallOutcome, CallRet, Fields, MonLine, StateLine, TraceEvent,
};
use nethacked_types::{Coord, DamageType};

/// The state lines of one tag in the trace's first block, in order.
fn first_block(t: &oracle::Trace, tag: &str) -> Vec<StateLine> {
    let mut out = Vec::new();
    for e in &t.events {
        let TraceEvent::State { tag: g, text } = e else {
            break;
        };
        if g == tag {
            out.push(StateLine::parse(g, text).expect("a state line"));
        }
    }
    out
}

fn merged(lines: &[StateLine]) -> Fields {
    let mut f = Fields::new();
    for l in lines {
        f.extend(l.fields.clone());
    }
    f
}

#[test]
fn the_hero_fields_of_the_attacks_are_written_back_and_a_plant_is_found() {
    let t = oracle::load("hit-drst");
    let (mut w, skipped) = world_with_skipped(&t);
    let want = merged(&first_block(&t, "hero"));
    assert_eq!(w.plight.uhppeak, 16, "uhppeak is read");
    assert!(
        hero_diff(&w, &want).is_empty(),
        "{:?}",
        hero_diff(&w, &want)
    );
    assert!(!skipped.contains("hero.ublessed"), "u.ublessed is read");
    assert!(!skipped.contains("hero.uhppeak"));
    for (name, plant) in [
        (
            "uswldtim",
            (|w: &mut nethacked_sim::SimulationWorld| w.plight.uswldtim = 7) as fn(&mut _),
        ),
        ("usick_type", |w| w.plight.usick_type = 2),
        ("uhppeak", |w| w.plight.uhppeak = 99),
        ("ublessed", |w| w.divine_protection = 3),
    ] {
        let mut planted = w.clone();
        plant(&mut planted);
        assert_eq!(hero_diff(&planted, &want), vec![name.to_string()]);
    }
    w.plight.uhppeak = 17;
    assert_eq!(hero_diff(&w, &want), vec!["uhppeak".to_string()]);
}

fn mon_line(t: &oracle::Trace, id: u32) -> MonLine {
    let lines = first_block(t, "mon");
    let own: Vec<_> = lines
        .into_iter()
        .filter(|l| l.words[0] == id.to_string())
        .collect();
    MonLine::from_fields(id, merged(&own))
}

#[test]
fn a_long_worms_tail_and_a_minions_emin_are_written_back_and_a_plant_is_found() {
    let t = oracle::load("worm-cut");
    let (w, skipped) = world_with_skipped(&t);
    let line = mon_line(&t, 59);
    assert!(line.fields.contains_key("wtail") && line.fields.contains_key("wormno"));
    assert!(mon_diff(&w, &line).is_empty(), "{:?}", mon_diff(&w, &line));
    assert!(
        !skipped
            .iter()
            .any(|s| s.contains("wtail") || s.contains("wormno")),
        "{skipped:?}"
    );
    let mut planted = w.clone();
    planted.worms.segments[1].pop();
    assert_eq!(mon_diff(&planted, &line), vec!["wtail".to_string()]);
    planted = w.clone();
    planted.worms.growtime[1] = 3;
    assert_eq!(mon_diff(&planted, &line), vec!["wtail".to_string()]);

    let (w, lines) = whole_trace("makemon-all");
    let minion = lines
        .iter()
        .rev()
        .find(|l| l.tag == "mon" && l.fields.contains_key("emin"));
    let id: u32 = minion.expect("a minion in makemon-all").words[0]
        .parse()
        .unwrap();
    let own = lines
        .iter()
        .filter(|l| l.tag == "mon" && l.words[0] == id.to_string());
    let line = MonLine::from_fields(id, merged(&own.cloned().collect::<Vec<_>>()));
    assert!(mon_diff(&w, &line).is_empty(), "{:?}", mon_diff(&w, &line));
    let mut planted = w.clone();
    let aid = oracle::mon_by_id(&planted, id).unwrap();
    let emin = planted.arena.actors[aid].mon.emin.as_mut().unwrap();
    emin.min_align = emin.min_align.wrapping_add(1);
    assert_eq!(mon_diff(&planted, &line), vec!["emin".to_string()]);
}

/// The first block of corpse-timer with two more piles, 900 and 901, and the floor of
/// `level floor` in the order `order`.
fn floor_world(order: &str) -> nethacked_sim::SimulationWorld {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/oracle/traces/corpse-timer.trace"
    );
    let text = std::fs::read_to_string(path).unwrap();
    let pile = |id: u32, x: u32| {
        format!(
            r#"sq {x} 4 pile=[{{"o_id":{id},"otyp":265,"quan":1,"spe":2,"corpsenm":12,"owt":300,"known":1,"age":3}}]"#
        )
    };
    let new = format!("level floor{order}\n{}\n{}\n", pile(900, 4), pile(901, 5));
    let t =
        oracle::parse(&text.replacen("level floor\n", &new, 1)).expect("the edited trace parses");
    oracle::world_from_trace(&t)
}

/// The world after every state line of the trace, and its `sq` lines.
fn whole_trace(name: &str) -> (nethacked_sim::SimulationWorld, Vec<StateLine>) {
    let t = oracle::load(name);
    let mut l = oracle::Loader::new(&t);
    let lines = t
        .events
        .iter()
        .filter_map(|e| l.apply_event(e))
        .collect::<Vec<_>>();
    l.end_group();
    (l.world, lines)
}

#[test]
fn the_timers_of_an_object_and_the_order_of_the_floor_are_written_back() {
    let (w, lines) = whole_trace("corpse-timer");
    let sq = lines
        .iter()
        .find(|l| l.tag == "sq" && l.words[..2] == ["9", "5"])
        .unwrap();
    let at = Coord::new_unchecked(9, 5);
    assert!(
        sq.fields["pile"][0]["timers"].is_array(),
        "the trace has a timer"
    );
    // the line has the pile only: what the diff says of the pile is what is compared
    let of_pile = |w: &nethacked_sim::SimulationWorld| {
        let d = sq_diff(w, at, &sq.fields);
        d.into_iter()
            .filter(|n| n.contains('['))
            .collect::<Vec<_>>()
    };
    assert!(of_pile(&w).is_empty(), "{:?}", of_pile(&w));
    // a timer that is not C's is found, and so is a missing one
    let id = w.arena.items_at_floor(at)[0];
    let target = nethacked_sim::object_timers::ObjectTimerTarget::Active(id);
    let mut planted = w.clone();
    planted.cancel_object_timers(target);
    assert!(
        of_pile(&planted).iter().any(|d| d.ends_with("timers")),
        "{:?}",
        of_pile(&planted)
    );
    // the floor is `fobj`'s order: the list of `level floor`, else the age
    assert_eq!(oracle::floor_order(&floor_world("")), vec![901, 900]);
    assert_eq!(
        oracle::floor_order(&floor_world(" 900 901")),
        vec![900, 901]
    );
}

#[test]
fn every_row_of_mhitm_loads_with_its_staged_world() {
    let rows = load_mhitm_table();
    assert_eq!(rows.len(), 468);
    let handlers: std::collections::BTreeSet<_> = rows.iter().map(|r| r.handler.as_str()).collect();
    assert_eq!(handlers.len(), 39);
    for r in &rows {
        assert!(!r.draws.is_empty() || r.mhm.damage >= 0, "case {}", r.case);
        let (a, d) = (r.magr_in(r.world()), r.mdef_in(r.world()));
        assert_ne!(a, d, "case {}", r.case);
        assert_eq!(r.mhm_before().damage, 4);
    }
    let rust = rows
        .iter()
        .find(|r| r.handler == "rust" && r.branch == "hvm")
        .unwrap();
    assert_eq!((rust.seed, rust.damn, rust.damd), (4000, 2, 6));
    assert_eq!(rust.draws.len(), 2);
    assert_eq!(
        rust.mhm,
        MhitmData {
            dieroll: 10,
            ..Default::default()
        }
    );
}

/// How a card calls `replay_mhitm`: its handler runs on the clone and gives back
/// `mhm` and the events. A row of a handler that is still a stub differs.
#[test]
fn replay_mhitm_runs_a_handler_on_each_row_and_compares_it() {
    let rows = load_mhitm_table();
    let row = rows
        .iter()
        .find(|r| r.handler == "rust" && r.branch == "mvh")
        .unwrap();
    let report = replay_mhitm(row, |w, r| {
        let (magr, mdef) = (r.magr_in(w), r.mdef_in(w));
        let mut mhm = r.mhm_before();
        let mut events = Vec::new();
        w.mhitm_adtyping(
            magr,
            &r.attack(DamageType::Rust),
            mdef,
            &mut mhm,
            &mut events,
        );
        (mhm, events)
    });
    println!("{}", report.summary());
    assert_eq!(report.calls, 1);
    assert_eq!(
        report.agreed + report.differed.len() + report.entered_calls(),
        1
    );
    // a planted difference in `mhm` is found
    let wrong = replay_mhitm(row, |_, r| {
        (
            MhitmData {
                damage: 99,
                ..r.mhm
            },
            Vec::new(),
        )
    });
    assert!(
        wrong.differed[0]
            .diffs
            .iter()
            .any(|d| d.text.starts_with("mhm")),
        "{}",
        wrong.summary()
    );
    // doing what C did agrees only when the draws and lines agree: no draws is a difference
    let none = replay_mhitm(row, |_, r| (r.mhm, Vec::new()));
    assert_eq!(none.agreed, 0, "C drew {} times", row.draws.len());
}

/// How a card calls `replay_calls` for a function of the new `@calls`: here `hitmu`
/// of `hit-drst`, with an adapter that is not written yet.
#[test]
fn replay_calls_reads_the_new_calls_of_the_attacks() {
    let t = oracle::load("hit-drst");
    let r = replay_calls(&t, "hitmu", |_, a| {
        assert!(a.mon.is_some(), "hitmu has the monster that strikes");
        CallOutcome::new(CallRet::Int(0), Vec::new())
    });
    println!("{}", r.summary());
    assert!(r.calls > 0);
    assert_eq!(r.calls, r.agreed + r.differed.len() + r.entered_calls());
}

/// GR9-14: the lines a call changed are the next row's start. Row 28 (a
/// brown pudding rots the small shield) leaves the hero's pack changed, and the
/// next row's staged hero has that pack. A row with a cloak of protection
/// (`mc=1`) stages it and the kit's cleanup takes it off again: the pack of
/// that cleanup is the next row's start too (F150).
#[test]
fn a_row_starts_from_what_the_rows_before_it_changed() {
    let rows = load_mhitm_table();
    let mut checked = 0;
    for pair in rows.windows(2) {
        // A cloak of protection is staged anew by the row that has one.
        if pair[1].mc {
            continue;
        }
        let lines: Vec<StateLine> = pair[0]
            .changed
            .iter()
            .chain(&pair[0].cleaned)
            .filter(|l| l.tag == "hero" && l.fields.contains_key("pack"))
            .cloned()
            .collect();
        if lines.is_empty() {
            continue;
        }
        let want = merged(&lines);
        let mut pack = Fields::new();
        pack.insert("pack".into(), want["pack"].clone());
        let got: Vec<String> = hero_diff(pair[1].world(), &pack)
            .into_iter()
            .filter(|d| d.starts_with("pack"))
            .collect();
        assert!(
            got.is_empty(),
            "case {} leaves a pack that case {} lacks: {got:?}",
            pair[0].case,
            pair[1].case
        );
        checked += 1;
    }
    assert!(checked > 0);
}

/// GR9-18: the adapter gets the whole `ret` line, and the fields it computes
/// are compared with C's (`hitflags=0` in every knockback of `mm-rust`).
#[test]
fn the_result_fields_of_a_ret_line_are_given_and_compared() {
    let t = oracle::load("mm-rust");
    let mut seen = Vec::new();
    let report = replay_calls(&t, "mhitm_knockback", |_w, a| {
        seen.push(a.ret_int("hitflags"));
        let mut out = CallOutcome::new(CallRet::Int(0), vec![]);
        out.results.insert("hitflags".into(), 1);
        out
    });
    assert!(!seen.is_empty());
    assert!(seen.iter().all(|h| *h == Some(0)));
    let calls = seen.len();
    let wrong = report
        .differed
        .iter()
        .flat_map(|d| d.diffs.iter())
        .filter(|d| d.text.starts_with("ret hitflags"))
        .count();
    assert_eq!(wrong, calls, "a hitflags Rust got wrong is reported");
    let unchecked = replay_calls(&t, "mhitm_knockback", |_w, _a| {
        CallOutcome::new(CallRet::Int(0), vec![])
    });
    assert!(unchecked.skipped.contains("ret.hitflags"));
}

/// GR9-21 and GR9-22: a quoted text keeps its spaces, and the hero is 0.
#[test]
fn a_quoted_argument_keeps_its_spaces_and_the_hero_is_actor_0() {
    let l = StateLine::parse("call", "zhitu - fltxt=\"blast of fire\" sx=3").unwrap();
    assert_eq!(l.fields["fltxt"], "blast of fire");
    assert_eq!(l.words, vec!["zhitu", "-"]);
    let t = oracle::load("mm-rust");
    let mut who = Vec::new();
    replay_calls(&t, "mhitm_knockback", |w, a| {
        let mut hero = a.clone();
        hero.fields.insert("mdef".into(), 0.into());
        who.push((
            a.actor(w, "mdef") == Some(w.player_id),
            hero.actor(w, "mdef") == Some(w.player_id),
        ));
        CallOutcome::new(CallRet::Int(0), vec![])
    });
    assert_eq!(who[0], (false, true));
}

/// GR9-19: in a trace of O7's kind a missing `timers` means C has no timer, so a
/// timer the engine alone has is reported; an older trace keeps the lax rule.
#[test]
fn a_timer_only_the_engine_has_is_reported_in_a_trace_of_o7s_kind() {
    let (w, lines) = whole_trace("corpse-timer");
    let sq = lines
        .iter()
        .find(|l| l.tag == "sq" && l.words[..2] == ["9", "5"])
        .unwrap();
    let mut bare = sq.clone();
    bare.fields.get_mut("pile").unwrap()[0]
        .as_object_mut()
        .unwrap()
        .remove("timers");
    let at = Coord::new_unchecked(9, 5);
    let timers = |l: &oracle::Loader| {
        let want = l.marked(&bare).fields;
        sq_diff(&w, at, &want)
            .into_iter()
            .any(|d| d.ends_with("timers"))
    };
    // F151: the rule is the loaded trace's: the older trace's loader is made last
    // and the first loader still compares under its own rule
    let o7 = oracle::Loader::new(&oracle::load("hit-phys"));
    let older = oracle::Loader::new(&oracle::load("altar-drop"));
    assert!(
        timers(&o7),
        "hit-phys records the timers: the engine's timer is not C's"
    );
    assert!(!timers(&older), "an older trace is not compared");
    assert!(timers(&o7), "and the first is compared as before");
}

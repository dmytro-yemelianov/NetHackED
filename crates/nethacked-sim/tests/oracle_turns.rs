//! Replays the C traces of resting (C: allmain.c moveloop_core,
//! maybe_generate_rnd_mon, u_calc_moveamt, regen_hp, regen_pw; eat.c
//! gethungry; attrib.c exerper, exerchk) turn by turn: every C draw, HP and
//! Pw after each search, the messages and the state at the end. Then the
//! live random spawn, which no trace has (mongen is off in all of them).

#[path = "support/isaac64.rs"]
mod isaac64;

use nethacked_arena::{ItemLocation, ItemRecord};
use nethacked_i18n::Messages;
use nethacked_sim::oracle::{self, Trace, TraceEvent};
use nethacked_sim::{ActionAst, Buc, CharacterConfig, Coord, GameEvent, ItemClass};
use nethacked_sim::{Gender, RaceId, RoleId, SimulationWorld, Tile};
use nethacked_types::{Alignment, Locale};

const HERE: Coord = Coord::new_unchecked(10, 5);

/// The trace's Valkyrie alone at (10,5) on a floor, her state and C's debug
/// flags from the header.
fn world(t: &Trace) -> SimulationWorld {
    let config = CharacterConfig {
        name: "wizard".into(),
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        gender: Gender::Female,
        alignment: Alignment::Neutral,
    };
    let mut w = SimulationWorld::new_with_character(1, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    for (x, y) in (9..=11).flat_map(|x| (4..=6).map(move |y| (x, y))) {
        w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
    }
    w.level.traps.clear();
    w.level.engravings.clear();
    w.arena.actors.get_mut(pid).unwrap().coord = HERE;
    oracle::hero_from_header(&mut w, t);
    w
}

fn carry(w: &mut SimulationWorld, name: &str, weight: u32) {
    let pid = w.player_id;
    w.arena.spawn_item(ItemRecord {
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: name.into(),
        class: ItemClass::Ball,
        weight,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(pid),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 0,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
    });
}

fn num(t: &Trace, k: &str) -> u32 {
    t.header[k].parse().unwrap()
}

/// The counts typed before each `s`, in order.
fn counts(t: &Trace) -> Vec<u32> {
    let mut counts = Vec::new();
    let mut n = 0;
    for e in &t.events {
        let TraceEvent::Cmd(c) = e else { continue };
        match c.strip_prefix("key ") {
            Some("s") => counts.push(std::mem::take(&mut n)),
            Some(k) => n = n * 10 + k.parse::<u32>().unwrap(),
            None => {}
        }
    }
    counts
}

/// HP and Pw after each turn from C's draws: `regen_hp` heals one when
/// `ulevel + Con > rn2(100)`, `regen_pw` adds `rn1(upper, 1)`.
fn c_hp_pw(t: &Trace) -> Vec<(u32, u32)> {
    let (xl, con) = (num(t, "xl"), num(t, "Co"));
    let (mut hp, mut pw) = (num(t, "hp"), num(t, "pw"));
    let mut turns = vec![(hp, pw)];
    for d in oracle::draws(t) {
        match d.site.split(' ').next() {
            Some("maybe_generate_rnd_mon") => turns.push((hp, pw)),
            Some("regen_hp") => {
                hp = (hp + u32::from(xl + con > d.result as u32)).min(num(t, "hpmax"))
            }
            Some("regen_pw") => pw = (pw + 1 + d.result as u32).min(num(t, "pwmax")),
            _ => {}
        }
        *turns.last_mut().unwrap() = (hp, pw);
    }
    turns
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// Replays every count of the trace with all of C's draws on the tape and
/// returns the events. C's counted search (cmd.c parse, rhack,
/// timed_occupation): the first search leaves `count - 1` repeats; each
/// further one counts down, and its turn sees the new count; an interrupt
/// clears the count and the occupation searches once more. The trace's end
/// stands in for `stop_occupation` (S2b).
fn rest(name: &str, w: &mut SimulationWorld, t: &Trace) -> Vec<GameEvent> {
    let (start, end): (u64, u64) = (num(t, "moves").into(), t.end["moves"].parse().unwrap());
    let c = c_hp_pw(t);
    w.attach_tape(oracle::draws(t));
    let mut events = Vec::new();
    for count in counts(t) {
        w.moveloop.multi = count;
        let mut occupied = true;
        while occupied && w.scheduler.turn < end {
            w.moveloop.multi = w.moveloop.multi.saturating_sub(1);
            occupied = w.moveloop.multi > 0;
            events.extend(w.step_player_action(ActionAst::Search));
            let p = &w.arena.actors[w.player_id];
            let turn = w.scheduler.turn;
            let want = c[(turn - start) as usize];
            assert_eq!(
                (p.hp, w.player_pw),
                want,
                "{name}: HP and Pw at moves {turn}"
            );
        }
    }
    assert_eq!(w.tape_left(), 0, "{name}: C draws Rust did not make");
    let p = &w.arena.actors[w.player_id];
    let got = [
        ("hp", p.hp as i64),
        ("hpmax", p.max_hp as i64),
        ("pw", w.player_pw as i64),
        ("pwmax", w.player_max_pw as i64),
        ("moves", w.scheduler.turn as i64),
        ("nutrition", w.player_nutrition as i64),
    ];
    for (key, value) in got {
        assert_eq!(value.to_string(), t.end[key], "{name}: {key}");
    }
    events
}

/// The engine's messages against C's, without the count prompt (agent),
/// the search's own line (not C) and `stop_occupation`'s (S2b).
fn check_messages(name: &str, events: &[GameEvent], t: &Trace) {
    let ours = lines(events);
    let nothing = Messages::search_nothing(Locale::En);
    let ours: Vec<_> = ours.into_iter().filter(|l| l != nothing).collect();
    let c = oracle::messages(t);
    let skip = |m: &String| m.starts_with("Count:") || m == "You stop searching.";
    let c: Vec<_> = c.into_iter().filter(|m| !skip(m)).collect();
    assert_eq!(ours, c, "{name}: messages");
}

#[test]
fn rest_at_level_1_heals_on_c_draws() {
    let t = oracle::load("rest-xl1");
    let mut w = world(&t);
    let events = rest("rest-xl1", &mut w, &t);
    check_messages("rest-xl1", &events, &t);
}

#[test]
fn rest_at_level_14_takes_the_speed_draw_each_turn() {
    let t = oracle::load("rest-xl14");
    let mut w = world(&t);
    // Her level intrinsics (Fast at 7), as the unrecorded #levelchange gave them.
    w.adjabil(1, 14);
    let events = rest("rest-xl14", &mut w, &t);
    check_messages("rest-xl14", &events, &t);
}

#[test]
fn rest_burdened_regains_energy_and_is_interrupted() {
    let t = oracle::load("rest-burdened");
    let mut w = world(&t);
    carry(&mut w, "heavy iron ball", 480);
    carry(&mut w, "heavy iron ball", 480);
    let burdened = nethacked_core::inventory::EncumbranceTier::Burdened;
    assert_eq!(w.hero_encumbrance(), burdened);
    let events = rest("rest-burdened", &mut w, &t);
    check_messages("rest-burdened", &events, &t);
}

#[test]
fn rest_long_gets_hungry_and_checks_exercise_when_the_count_ends() {
    let t = oracle::load("rest-long");
    let mut w = world(&t);
    let attrs = w.progress.attr_base;
    let events = rest("rest-long", &mut w, &t);
    check_messages("rest-long", &events, &t);
    for k in ["St", "Dx", "Co", "In", "Wi", "Ch"] {
        assert_eq!(t.end[k], t.header[k], "C: {k}");
    }
    assert_eq!(w.progress.attr_base, attrs, "attributes after");
}

#[test]
fn debug_mongen_is_read_after_the_draw() {
    // C makemon returns at once under debug_mongen: a winning rn2(70)
    // makes no monster and no further draw.
    let mut t = oracle::load("rest-xl1");
    for e in &mut t.events {
        if let TraceEvent::Rng(d) = e {
            if d.site.starts_with("maybe_generate_rnd_mon") {
                d.result = 0;
                break;
            }
        }
    }
    let mut w = world(&t);
    rest("rest-xl1 (rn2(70)=0)", &mut w, &t);
    assert_eq!(w.arena.actors.len(), 1, "no monster");
}

#[test]
fn a_random_monster_arrives_out_of_sight() {
    let t = oracle::load("rest-long");
    let mut w = world(&t);
    w.moveloop.debug_mongen = false;
    // C makemon_rnd_goodpos: x = rn1(COLNO - 3, 2), y = rn2(ROWNO), until a
    // good spot out of the hero's sight; rn2(70) = 0 first.
    let mut g = isaac64::seeded(11);
    let raw: Vec<u64> = (0..400).map(|_| g.next_u64()).collect();
    let (seen, _) = w.compute_perception();
    let mut c = isaac64::seeded(11);
    let want = std::iter::from_fn(|| {
        let x = 2 + isaac64::rn2_with(&mut c, 77) as usize;
        Some(Coord::new_unchecked(
            x,
            isaac64::rn2_with(&mut c, 21) as usize,
        ))
    })
    .take(50)
    .find(|&s| w.level.is_passable(s) && !seen.contains(&s) && s != HERE);
    w.attach_raw(std::iter::once(0).chain(raw).collect());
    w.step_player_action(ActionAst::Search);
    let pid = w.player_id;
    let spawned: Vec<Coord> = w
        .arena
        .actors
        .iter()
        .filter(|(id, _)| *id != pid)
        .map(|(_, a)| a.coord)
        .collect();
    assert_eq!(spawned, want.into_iter().collect::<Vec<_>>());
    assert!(!seen.contains(&spawned[0]), "out of sight");
}

#[test]
fn turn_state_is_saved_and_old_saves_load_without_it() {
    let t = oracle::load("rest-xl1");
    let w = world(&t);
    assert!(w.moveloop.debug_mongen && w.moveloop.debug_hunger);
    let mut v = serde_json::to_value(&w).unwrap();
    assert!(v.as_object_mut().unwrap().remove("moveloop").is_some());
    let back: SimulationWorld = serde_json::from_value(v).unwrap();
    assert_eq!(back.moveloop, Default::default());
}

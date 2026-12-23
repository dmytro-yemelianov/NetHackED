//! Card T1, the temple's priest (C priest.c), against the `temple-*` traces of
//! O1. Their replay stops at the first command on `dosounds` (C1), and the
//! hero reaches `intemple` and `priest_talk` through `check_special_room`
//! (S1) and `domonnoise` (C1): each test takes the world of the trace before
//! the command, calls the port with the draws C made in it, and compares its
//! lines and the priest's record with C's.

use nethacked_arena::ActorId;
use nethacked_sim::events::GameEvent;
use nethacked_sim::oracle::{self, mon_fields, Draw, Loader, StateLine, Trace, TraceEvent};
use nethacked_sim::{SimulationWorld, Tile};
use nethacked_types::{Alignment, Coord};
use serde_json::Value;

/// The loader of trace `name` at the command before the first line that
/// says `needle`, and the events of that command and the `groups - 1`
/// commands after it.
pub(crate) fn before(name: &str, needle: &str, groups: usize) -> (Loader, Vec<TraceEvent>) {
    let t = oracle::load(name);
    let says =
        |e: &TraceEvent| matches!(e, TraceEvent::Msg(m) | TraceEvent::Ask(m) if m.contains(needle));
    let at = t
        .events
        .iter()
        .position(says)
        .unwrap_or_else(|| panic!("{name}: {needle}"));
    let cmd = t.events[..at].iter().rposition(is_cmd).expect("a command");
    split(&t, cmd, groups)
}

/// [`before`] the command `n` (from 0) of trace `name`.
pub(crate) fn before_cmd(name: &str, n: usize, groups: usize) -> (Loader, Vec<TraceEvent>) {
    let t = oracle::load(name);
    let mut cmds = t.events.iter().enumerate().filter(|(_, e)| is_cmd(e));
    let cmd = cmds.nth(n).expect("the command").0;
    split(&t, cmd, groups)
}

fn is_cmd(e: &TraceEvent) -> bool {
    matches!(e, TraceEvent::Cmd(_))
}

/// The loader of `t` before its event `cmd`, and the events of `groups`
/// commands from it.
fn split(t: &Trace, cmd: usize, groups: usize) -> (Loader, Vec<TraceEvent>) {
    let mut end = cmd + 1;
    for _ in 0..groups {
        let next = t.events[end..].iter().position(is_cmd);
        end = next.map_or(t.events.len(), |n| end + n + 1);
    }
    let mut l = Loader::new(t);
    for e in &t.events[..cmd] {
        l.apply_event(e);
    }
    l.end_group();
    (l, t.events[cmd..end.min(t.events.len())].to_vec())
}

/// C's draws in `events` at the functions `funcs`.
pub(crate) fn draws_at(events: &[TraceEvent], funcs: &[&str]) -> Vec<Draw> {
    let at = |d: &&Draw| d.site.split(' ').next().is_some_and(|f| funcs.contains(&f));
    let draws = events.iter().filter_map(|e| match e {
        TraceEvent::Rng(d) => Some(d),
        _ => None,
    });
    draws.filter(at).cloned().collect()
}

/// C's messages in `events`.
pub(crate) fn msgs(events: &[TraceEvent]) -> Vec<String> {
    let said = events.iter().filter_map(|e| match e {
        TraceEvent::Msg(m) => Some(m.clone()),
        _ => None,
    });
    said.collect()
}

/// The engine's messages.
pub(crate) fn said(events: &[GameEvent]) -> Vec<String> {
    let lines = events.iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    });
    lines.collect()
}

/// The first state line `tag` of `events` whose first word is `word`.
pub(crate) fn line_of(events: &[TraceEvent], tag: &str, word: Option<&str>) -> StateLine {
    let lines = events.iter().filter_map(|e| match e {
        TraceEvent::State { tag: t, text } if t == tag => StateLine::parse(t, text).ok(),
        _ => None,
    });
    let mut lines =
        lines.filter(|l| word.is_none_or(|w| l.words.first().map(String::as_str) == Some(w)));
    lines.next().unwrap_or_else(|| panic!("no {tag} {word:?}"))
}

/// Moves the hero of `l` to the square of the hero line of `events`, as
/// her command did before the call.
pub(crate) fn hero_to(l: &mut Loader, events: &[TraceEvent]) {
    let mut line = line_of(events, "hero", None);
    line.fields.retain(|k, _| k == "x" || k == "y");
    l.apply(&line);
}

/// The temple's priest.
pub(crate) fn priest(w: &SimulationWorld) -> ActorId {
    let mut all = w.arena.actors.iter();
    all.find_map(|(id, a)| a.mon.ispriest.then_some(id))
        .expect("a priest")
}

/// C's `epri` of monster `m_id` after `events`: the one of its line, or
/// `before` when C wrote none (the record did not change).
fn c_epri(events: &[TraceEvent], m_id: u32, before: &Value) -> Value {
    let id = m_id.to_string();
    let lines = events.iter().filter_map(|e| match e {
        TraceEvent::State { tag, text } if tag == "mon" => StateLine::parse(tag, text).ok(),
        _ => None,
    });
    let mut ours = lines.filter(|l| l.words.first() == Some(&id));
    ours.find_map(|l| l.fields.get("epri").cloned())
        .unwrap_or_else(|| before.clone())
}

/// C priest.c:410-494 `intemple`: the priest of the temple the hero enters
/// intones, greets the pilgrim, and she feels peace in her god's temple
/// (temple-coaligned) or menace in another's (temple-cross); the times of
/// the next lines are C's.
// C: priest.c intemple
#[test]
fn a_priest_greets_a_pilgrim_who_enters_his_temple() {
    for name in ["temple-coaligned", "temple-cross"] {
        let (mut l, cmd) = before(name, "intones:", 1);
        hero_to(&mut l, &cmd);
        let mut w = l.world;
        // `hero_to` put her in the temple's room; she comes from outside it
        w.hero_rooms.urooms0 = Default::default();
        let p = priest(&w);
        let room = w.arena.actors[p].mon.epri.as_ref().unwrap().shroom;
        let was = mon_fields(&w, p)["epri"].clone();
        w.attach_tape(draws_at(&cmd, &["intemple"]));
        let mut events = Vec::new();
        w.intemple(i32::from(room), &mut events);
        assert_eq!(said(&events), msgs(&cmd)[..3], "{name}");
        assert_eq!(w.tape_left(), 0, "{name}");
        let m_id = w.arena.actors[p].mon.m_id;
        assert_eq!(
            mon_fields(&w, p)["epri"],
            c_epri(&cmd, m_id, &was),
            "{name}"
        );
    }
}

/// C priest.c:418-421: a hero already in the temple hears nothing more.
// C: priest.c intemple
#[test]
fn a_hero_already_in_the_temple_is_not_greeted_again() {
    let (mut l, cmd) = before("temple-coaligned", "intones:", 1);
    hero_to(&mut l, &cmd);
    let mut w = l.world;
    w.move_update(false);
    w.move_update(false); // she stays in it
    let room = w.arena.actors[priest(&w)].mon.epri.as_ref().unwrap().shroom;
    w.attach_tape(Vec::new());
    let mut events = Vec::new();
    w.intemple(i32::from(room), &mut events);
    assert!(said(&events).is_empty());
}

/// C's questions in `events`.
pub(crate) fn asks(events: &[TraceEvent]) -> Vec<String> {
    let asked = events.iter().filter_map(|e| match e {
        TraceEvent::Ask(m) => Some(m.clone()),
        _ => None,
    });
    asked.collect()
}

/// The hero's answer to a `getlin` in `events` (`cmd line <text>`).
pub(crate) fn answer(events: &[TraceEvent]) -> String {
    let lines = events.iter().filter_map(|e| match e {
        TraceEvent::Cmd(c) => c.strip_prefix("line ").map(str::to_string),
        _ => None,
    });
    lines.into_iter().next().expect("an answer")
}

/// C's hero fields that `keys` name after `events`, and the engine's.
fn hero_kept(
    w: &SimulationWorld,
    events: &[TraceEvent],
    keys: &[&str],
) -> Vec<(String, Value, Value)> {
    let c = line_of(events, "hero", None).fields;
    let rust = oracle::hero_fields(w);
    let kept = c.into_iter().filter(|(k, _)| keys.contains(&k.as_str()));
    kept.map(|(k, v)| (k.clone(), v, rust[&k].clone()))
        .collect()
}

/// The hero's `props` one turn on: C writes them after the turn's
/// `nh_timeout` (timeout.c), which takes one off each timeout.
fn ticked(props: &Value) -> Value {
    const TIMEOUT: u64 = 0x00ff_ffff; // C prop.h TIMEOUT
    let tick = |p: &Value| {
        let mut p = p.as_array().unwrap().clone();
        let intrinsic = p[3].as_u64().unwrap();
        if intrinsic & TIMEOUT > 0 {
            p[3] = (intrinsic - 1).into();
        }
        Value::Array(p)
    };
    props.as_array().unwrap().iter().map(tick).collect()
}

/// C's `u.ublessed` after `events` (the oracle skips the field), or `before`.
fn c_ublessed(events: &[TraceEvent], before: u32) -> u64 {
    let c = line_of(events, "hero", None).fields;
    c.get("ublessed")
        .and_then(Value::as_u64)
        .unwrap_or(u64::from(before))
}

/// C priest.c:629-709 `priest_talk`: a hero with gold is asked for C's sum
/// (the base, `rn1(101, 150 + 40 * cheapskates)`, and the two suggestions
/// of the question); each offer of the traces gets C's lines, gold,
/// protection, clairvoyance and cheapskate count: nothing (temple-none),
/// too little (temple-coaligned's first chat, temple-cross), enough for a
/// blessing (temple-pious), for protection (temple-coaligned's second) and
/// more than enough (temple-generous).
// C: priest.c priest_talk
#[test]
fn a_priest_rewards_an_offer_as_c_does() {
    let chats = [
        ("temple-none", "(base 184)"),
        ("temple-coaligned", "(base 184)"),
        ("temple-coaligned", "(base 252)"),
        ("temple-cross", "(base 213)"),
        ("temple-pious", "(base 184)"),
        ("temple-generous", "(base 184)"),
    ];
    for (name, base) in chats {
        let (l, cmd) = before(name, base, 2);
        let mut w = l.world;
        let p = priest(&w);
        let was = mon_fields(&w, p)["epri"].clone();
        let blessed = w.divine_protection;
        w.attach_tape(draws_at(&cmd, &["priest_talk", "next_ident"]));
        let mut events = Vec::new();
        let ask = w.priest_asks(p, &mut events);
        let c = msgs(&cmd);
        let line = said(&events)[0].trim_end_matches('.').to_string();
        // not modelled: flags.debug, whose line tells the base (the interface, M8)
        assert_eq!(c[0], format!("{line} (base {}).", ask.suggested), "{name}");
        assert_eq!(asks(&cmd)[0], ask.prompt, "{name}");
        let mut events = Vec::new();
        w.priest_offer(p, &ask, &answer(&cmd), &mut events);
        assert_eq!(said(&events), c[1..], "{name} {base}");
        assert_eq!(w.tape_left(), 0, "{name} {base}");
        let m_id = w.arena.actors[p].mon.m_id;
        assert_eq!(
            mon_fields(&w, p)["epri"],
            c_epri(&cmd, m_id, &was),
            "{name} {base}"
        );
        for (k, c, rust) in hero_kept(&w, &cmd, &["gold", "alignrecord", "props"]) {
            let rust = if k == "props" { ticked(&rust) } else { rust };
            assert_eq!(rust, c, "{name} {base} {k}");
        }
        let ublessed = c_ublessed(&cmd, blessed);
        assert_eq!(u64::from(w.divine_protection), ublessed, "{name} {base}");
    }
}

/// C monmove.c:1806-1812 `m_move` of a priest and priest.c:180-215
/// `pri_move`: a peaceful priest mills around his altar,
/// to a square `rn1(3, -1)` off it each way, where C's priest went
/// (temple-coaligned, the hero's second and third steps).
// C: priest.c pri_move
#[test]
fn a_peaceful_priest_mills_around_his_altar() {
    for n in [1, 2] {
        let (mut l, cmd) = before_cmd("temple-coaligned", n, 1);
        hero_to(&mut l, &cmd);
        let mut w = l.world;
        w.move_update(false);
        let p = priest(&w);
        let m_id = w.arena.actors[p].mon.m_id;
        let c = line_of(&cmd, "mon", Some(&m_id.to_string())).fields;
        let mut events = Vec::new();
        if n == 2 {
            w.attach_tape(draws_at(&cmd, &["intemple"]));
            w.intemple(3, &mut events);
        }
        w.set_apparxy(p); // dochug's, before m_move (C monmove.c)
        w.attach_tape(draws_at(&cmd, &["pri_move"]));
        let _ = w.m_move(p, false, &mut events);
        assert_eq!(w.tape_left(), 0, "cmd {n}");
        let at = w.arena.actors[p].coord;
        let was = |k: &str| c.get(k).and_then(Value::as_i64);
        assert_eq!(was("x").unwrap_or(20), at.x as i64, "cmd {n}");
        assert_eq!(was("y").unwrap_or(5), at.y as i64, "cmd {n}");
    }
}

/// C mon.c:4350-4358 `wakeup` of a peaceful priest in his temple and
/// priest.c:810-866 `ghod_hitsu`: the hero who attacks him angers him and
/// his god, who roars and sends C's bolt of lightning along the line to
/// her (temple-cross).
// C: priest.c ghod_hitsu
#[test]
fn a_god_strikes_the_hero_who_attacks_his_priest() {
    let (l, cmd) = before("temple-cross", "gets angry!", 1);
    let mut w = l.world;
    w.move_update(false); // the hero's rooms: the trace has none
    let p = priest(&w);
    let start = cmd
        .iter()
        .position(|e| matches!(e, TraceEvent::Msg(m) if m.ends_with("gets angry!")));
    let end = cmd
        .iter()
        .position(|e| matches!(e, TraceEvent::Rng(d) if d.site.starts_with("passive")));
    let ours = &cmd[start.unwrap()..end.unwrap()];
    let draws = ours.iter().filter_map(|e| match e {
        TraceEvent::Rng(d) => Some(d.clone()),
        _ => None,
    });
    w.attach_tape(draws.collect());
    let mut events = Vec::new();
    w.wakeup(p, true, &mut events);
    assert_eq!(said(&events), msgs(ours));
    assert_eq!(w.tape_left(), 0);
    assert!(!w.arena.actors[p].is_peaceful);
}

/// The world of temple-cross before the hero's attack, with her rooms.
fn cross_temple() -> (SimulationWorld, ActorId, Vec<TraceEvent>) {
    let (l, cmd) = before("temple-cross", "gets angry!", 1);
    let mut w = l.world;
    w.move_update(false); // the hero's rooms: the trace has none
    let p = priest(&w);
    (w, p, cmd)
}

fn reload(w: &SimulationWorld) -> SimulationWorld {
    let json = w.to_save_json().unwrap();
    SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap()
}

/// C priest.c:877-911 `angry_priest`: the priest of the temple the hero is
/// in gets angry (C's line, `setmangry`) and, his altar standing, stays its
/// priest; a save and a load keep his record and his hostility, but for the
/// times of his greetings (save.c:893 `forget_temple_entry`).
// C: priest.c angry_priest
#[test]
fn an_angry_priest_keeps_his_hostility_after_load() {
    let (mut w, p, cmd) = cross_temple();
    let mut events = Vec::new();
    w.angry_priest(&mut events);
    let angry = msgs(&cmd)
        .into_iter()
        .filter(|m| m.ends_with("gets angry!"));
    assert_eq!(said(&events), angry.collect::<Vec<_>>());
    let back = reload(&w);
    let (was, now) = (&w.arena.actors[p], &back.arena.actors[p]);
    assert!(now.mon.ispriest && !now.is_peaceful);
    let mut kept = was.mon.epri.clone();
    let times = kept.as_mut().unwrap();
    assert!(times.intone_time > 0 && times.enter_time > 0 && times.hostile_time > 0);
    (times.intone_time, times.enter_time) = (0, 0);
    (times.hostile_time, times.peaceful_time) = (0, 0);
    assert_eq!(now.mon.epri, kept);
    assert_eq!(now.malign, was.malign);
    w.arena.actors[p].mon.epri = kept;
    assert_eq!(mon_fields(&back, p), mon_fields(&w, p));
}

/// C priest.c:894-909: with his altar converted, the angry priest forgets
/// his shrine and roams as a minion of its god.
// C: priest.c angry_priest
#[test]
fn a_priest_whose_altar_is_converted_roams_as_a_minion() {
    let (mut w, p, _) = cross_temple();
    let epri = w.arena.actors[p].mon.epri.clone().unwrap();
    let at = Coord::new_unchecked(epri.shrpos.x as usize, epri.shrpos.y as usize);
    let Tile::Altar { align: was, .. } = *w.level.get_tile(at) else {
        panic!("no altar");
    };
    let mut other = [Alignment::Lawful, Alignment::Chaotic].into_iter();
    let align = other.find(|a| *a != was).unwrap();
    w.level.set_tile(at, Tile::shrine(align));
    w.angry_priest(&mut Vec::new());
    let m = &w.arena.actors[p];
    assert!(!m.mon.ispriest && m.mon.isminion && m.mon.epri.is_none());
    let emin = m.mon.emin.as_ref().unwrap();
    assert_eq!((emin.min_align, emin.renegade), (epri.shralign, false));
}

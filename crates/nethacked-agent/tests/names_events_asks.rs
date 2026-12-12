//! GR1-26: the questions C asked in the `names-events` trace, against what
//! the agent asks for the same command in the same pack. The sim replay
//! (`m4_gate1.rs`) has no questions to compare; these are the agent's.
//!
//! C reference: `invent.c getobj`, `do_wear.c accessory_or_armor_on`,
//! `pickup.c pickup`.

use nethacked_agent::{AgentSession, Answer, Command, Reply};
use nethacked_arena::ItemLocation;
use nethacked_data::ItemKindId as K;
use nethacked_sim::oracle::{self, TraceEvent};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Buc, Locale};

/// Questions of the trace that no code asks yet, with the card that brings
/// them. A question that is not here must be asked, and is compared.
const NOT_ASKED_YET: [(&str, &str); 1] = [(
    "Pick up what?",
    "A2 (the menu of `,`, pickup.c query_objlist)",
)];

/// The pack the trace's game carried: a, 3 daggers; b, boots; c, a scroll;
/// d, a potion; e, a ring; nothing wielded or worn.
fn names_events_pack() -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(1);
    w.set_locale(Locale::En);
    w.arena.items = Default::default();
    w.set_uwep(None);
    w.set_uquiver(None);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.set_dressing(None);
    w.unpaid_items.clear();
    let kinds = [
        K::DAGGER,
        K::FUMBLE_BOOTS,
        K::SCR_TELEPORTATION,
        K::POT_SLEEPING,
        K::RIN_PROTECTION,
    ];
    for kind in kinds {
        let at = ItemLocation::CarriedBy(w.player_id);
        let rec = w.ruleset.create_item_record_by_id(kind, at, Buc::Uncursed);
        let id = w.arena.spawn_item(rec.unwrap());
        w.arena.items[id].quantity = if kind == K::DAGGER { 3 } else { 1 };
    }
    w
}

/// The questions of each command of the trace, in order: `(key, ask)`.
fn trace_asks() -> Vec<(String, String)> {
    let t = oracle::load("names-events");
    let (mut key, mut asks, mut answering) = (String::new(), Vec::new(), false);
    for e in &t.events {
        match e {
            TraceEvent::Cmd(c) if c.starts_with("key ") && !answering => {
                key = c["key ".len()..].to_string();
            }
            TraceEvent::Ask(a) => {
                answering = true;
                asks.push((key.clone(), a.clone()));
            }
            TraceEvent::Msg(_) => answering = false,
            _ => {}
        }
    }
    asks
}

fn asked(reply: Reply) -> String {
    match reply {
        Reply::Ask(p) => p.text,
        other => panic!("expected a question, got {other:?}"),
    }
}

/// What the agent asks for each key of the trace (`nth` is the question's
/// place within the command).
fn ours(s: &mut AgentSession, key: &str, nth: usize) -> Option<String> {
    Some(match (key, nth) {
        ("d", _) => asked(s.command(Command::Drop, &[])),
        ("w", _) => asked(s.command(Command::Wield, &[])),
        ("W", _) => asked(s.command(Command::Wear, &[])),
        ("P", 0) => asked(s.command(Command::PutOn, &[])),
        ("P", 1) => asked(s.command(Command::PutOn, &[Answer::Item('e')])),
        _ => return None,
    })
}

#[test]
fn the_questions_of_names_events_are_the_agents() {
    let mut s = AgentSession::new_with_world(names_events_pack()).unwrap();
    let mut seen: Vec<(String, usize)> = Vec::new();
    for (key, want) in trace_asks() {
        let nth = seen.iter().filter(|(k, _)| *k == key).count();
        seen.push((key.clone(), nth));
        if let Some((_, card)) = NOT_ASKED_YET.iter().find(|(q, _)| *q == want) {
            eprintln!("not asked yet: {want} ({card})");
            continue;
        }
        let got =
            ours(&mut s, &key, nth).unwrap_or_else(|| panic!("no code asks {want:?} for {key}"));
        assert_eq!(got, want, "key {key}, question {nth}");
    }
    // the list names only questions the trace has
    for (q, _) in NOT_ASKED_YET {
        assert!(trace_asks().iter().any(|(_, a)| a == q), "{q}");
    }
}

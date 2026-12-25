//! M5c Q4: the questions of a vault's guard (vault.c `invault`) and of a priest (priest.c
//! `priest_talk`, minion.c `bribe`), asked and answered in play.

use nethacked_arena::ActorId;
use nethacked_core::Reply;
use nethacked_i18n::{Locale, Messages};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Direction, ItemClass};

use crate::m5c_gate1_tests::guard_at_the_door;
use crate::temple_tests::{before, hero_to, priest, said};

const NAME: &str = "\"Hello stranger, who are you?\" -";
const STRANGER: &str = "\"I don't know you.\"";

fn answer(w: &mut SimulationWorld, reply: Reply) -> Vec<String> {
    said(&w.step_player_action(ActionAst::Answer(reply)))
}

fn text(line: &str) -> Reply {
    Reply::Text(line.into())
}

fn gold_of(w: &SimulationWorld, mon: ActorId) -> i64 {
    let coins = w.minvent(mon).into_iter().map(|o| &w.arena.items[o]);
    let coins = coins.filter(|o| o.class == ItemClass::Coin);
    coins.map(|o| i64::from(o.quantity)).sum()
}

fn prompt(w: &SimulationWorld) -> Option<String> {
    w.pending_question().map(|q| q.text)
}

/// The hero of temple-coaligned chats with the priest of her god, `gold` on her: his
/// question waits. Its two sums.
fn chat(gold: u32, locale: Locale) -> (SimulationWorld, ActorId, i64, i64) {
    let (mut l, cmd) = before("temple-coaligned", "(base 184)", 2);
    hero_to(&mut l, &cmd);
    let mut w = l.world;
    w.move_update(false);
    (w.player_gold, w.locale) = (gold, locale);
    let p = priest(&w);
    let (me, him) = (w.hero_coord(), w.arena.actors[p].coord);
    let step = (him.x as i32 - me.x as i32, him.y as i32 - me.y as i32);
    let dirs = [
        Direction::North,
        Direction::South,
        Direction::East,
        Direction::West,
        Direction::NorthEast,
        Direction::NorthWest,
        Direction::SouthEast,
        Direction::SouthWest,
    ];
    let dir = dirs.into_iter().find(|d| {
        let (dx, dy) = d.delta();
        (dx as i32, dy as i32) == step
    });
    let turn = w.scheduler.turn;
    w.step_player_action(ActionAst::Chat(dir.expect("next to her")));
    assert_eq!(w.scheduler.turn, turn, "C waits in getlin");
    let asked = prompt(&w).expect("the priest asks");
    let sums: Vec<i64> = asked
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect();
    assert_eq!(asked, Messages::offer_prompt(sums[0], sums[1], locale));
    (w, p, sums[0], sums[1])
}

// C: priest.c priest_talk: twice the request buys protection
#[test]
fn a_priest_takes_the_gold_and_protects() {
    let (w, p, _, high) = chat(5000, Locale::En);
    // the question lives through a save
    let mut w: SimulationWorld = serde_json::from_str(&w.to_save_json().unwrap()).unwrap();
    let (blessed, turn, his) = (w.divine_protection, w.scheduler.turn, gold_of(&w, p));
    let lines = answer(&mut w, text(&high.to_string()));
    let gives = format!(" {high} zorkmids.");
    assert!(lines[0].starts_with("You give ") && lines[0].ends_with(&gives));
    assert_eq!(lines[1], "\"Thou hast been rewarded for thy devotion.\"");
    assert_eq!(i64::from(w.player_gold), 5000 - high);
    assert_eq!(gold_of(&w, p), his + high);
    assert!(w.divine_protection > blessed);
    assert_eq!(w.scheduler.turn, turn + 1, "the chat's move");
    assert_eq!(prompt(&w), None);
}

// C: priest.c priest_talk: only no protection at all is replaced; less than none grows by one
#[test]
fn a_priest_betters_a_protection_below_none() {
    let (mut w, _, _, high) = chat(5000, Locale::En);
    let outside = nethacked_data::props::intrinsic::FROMOUTSIDE;
    w.set_intrinsic(nethacked_data::Prop::Protection, outside);
    w.divine_protection = -50;
    let lines = answer(&mut w, text(&high.to_string()));
    assert_eq!(lines[1], "\"Thou hast been rewarded for thy devotion.\"");
    assert_eq!(w.divine_protection, -41, "nine points");
}

// C: priest.c priest_talk: "Cheapskate" with more than twice the offer left; no offer
#[test]
fn a_priest_scorns_too_little_and_escape() {
    let (mut w, p, low, _) = chat(5000, Locale::En);
    let count = |w: &SimulationWorld| {
        w.arena.actors[p]
            .mon
            .epri
            .as_ref()
            .unwrap()
            .cheapskate_count
    };
    let was = count(&w);
    let lines = answer(&mut w, text(&(low - 1).to_string()));
    assert_eq!(lines[1], "\"Cheapskate.\"");
    assert_eq!(i64::from(w.player_gold), 5000 - (low - 1));
    assert_eq!(count(&w), was + 1);
    let (mut w, p, ..) = chat(5000, Locale::En);
    let his = gold_of(&w, p);
    // getlin takes a line, no yes
    assert!(!answer(&mut w, Reply::Yes).is_empty() && prompt(&w).is_some());
    let lines = answer(&mut w, Reply::Quit);
    assert_eq!(
        lines[..2],
        ["You refuse.", "\"Thou shalt regret thine action!\""]
    );
    assert_eq!((w.player_gold, gold_of(&w, p)), (5000, his));
}

// C: vault.c invault, then allmain.c:358-374, once
#[test]
fn the_guard_takes_a_name_and_the_turn_ends_once() {
    let (mut asked, _) = guard_at_the_door(Locale::En);
    asked.plight.uevent.udemigod = true;
    asked.plight.udg_cnt = 50;
    let save = asked.to_save_json().unwrap();
    let croesus = "\"Oh, yes, of course.  Sorry to have disturbed you.\"";
    for (reply, line) in [
        (text("croesus"), croesus),
        (text("Fred"), STRANGER),
        (Reply::Quit, STRANGER),
    ] {
        let mut w: SimulationWorld = serde_json::from_str(&save).unwrap();
        let turn = w.scheduler.turn;
        assert_eq!(prompt(&w).as_deref(), Some(NAME));
        assert_eq!(answer(&mut w, reply)[0], line);
        assert_eq!((prompt(&w), w.scheduler.turn), (None, turn));
        assert_eq!(w.plight.udg_cnt, 49, "what follows invault, once");
        assert_eq!(w.findgd().is_some(), line == STRANGER);
        w.step_player_action(ActionAst::Wait);
        assert_eq!((w.scheduler.turn, w.plight.udg_cnt), (turn + 1, 48));
    }
}

// C: vault.c invault, trycount
#[test]
fn the_guard_asks_five_times_for_a_name() {
    let (mut w, _) = guard_at_the_door(Locale::En);
    for n in 1..5 {
        assert!(answer(&mut w, text("  ")).is_empty(), "{n}");
        assert_eq!(prompt(&w).as_deref(), Some(NAME), "{n}");
    }
    assert_eq!(answer(&mut w, text(""))[0], STRANGER);
    assert_eq!(prompt(&w), None);
}

#[test]
fn the_questions_are_asked_in_ukrainian() {
    let (_, _, low, high) = chat(5000, Locale::Uk);
    let asked = Messages::offer_prompt(low, high, Locale::Uk);
    assert!(asked.starts_with("Скільки ви пожертвуєте"));
    let (w, _) = guard_at_the_door(Locale::Uk);
    assert_eq!(prompt(&w).as_deref(), Some("«Привіт, чужинцю, хто ти?» -"));
}

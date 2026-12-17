//! The hero's gold in the commands (card A5), against the trace `purse`: what
//! C asks, shows, says and draws when the answer is `$`. The engine's side is
//! nethacked-sim/tests/purse_tests.rs.

use nethacked_agent::{AgentSession, Answer, Command, Prompt, PromptKind, Reply};
use nethacked_arena::ItemLocation;
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_i18n::Messages;
use nethacked_sim::oracle::{self, Draw, TraceEvent};
use nethacked_sim::{Buc, Direction, SimulationWorld, Tile};
use nethacked_types::{Coord, Locale};

#[path = "support/object_menus.rs"]
#[allow(dead_code)] // the pile of `object-menus` is not for these tests
mod object_menus;
use object_menus::{ask, hero, lay, new_object, of_prompt, pick, said, Shown};
#[allow(dead_code)]
#[path = "../../nethacked-sim/tests/support/one_hero.rs"]
mod one_hero;

fn session(w: SimulationWorld) -> AgentSession {
    AgentSession::new_with_world(w).unwrap()
}

/// The hero of `purse.lua`: 100 gold pieces, five things, 3 gold pieces on the
/// floor east of her.
fn stage() -> SimulationWorld {
    let mut w = hero();
    oracle::hero_from_header(&mut w, &oracle::load("purse"));
    w.knows_role(RoleId::Valkyrie);
    w.knows_race();
    let pid = w.player_id;
    for (letter, kind) in ('a'..).zip([
        K::DAGGER,
        K::POT_BOOZE,
        K::APPLE,
        K::RIN_PROTECTION,
        K::LEATHER_GLOVES,
    ]) {
        let id = new_object(&mut w, kind, ItemLocation::CarriedBy(pid), Buc::Uncursed, 0);
        let obj = &mut w.arena.items[id].obj;
        (obj.invlet, obj.pickup_prev) = (letter, true);
    }
    (w.player_gold, w.progress.purse_picked) = (100, true);
    for x in 13..=20 {
        w.level.set_tile(Coord::new_unchecked(x, 5), Tile::Room);
    }
    let gold = lay(&mut w, 3, K::GOLD_PIECE, 0);
    w.arena.items[gold].location = ItemLocation::Floor(Coord::new_unchecked(13, 5));
    w
}

/// The rows of `docallcmd`'s menu that the engine leaves out: `do_mgivenname`
/// (M7) and `donamelevel` (M8).
const NOT_MODELLED: [&str; 2] = ["a monster", "record an annotation for the current level"];

/// One command of the trace: its key, what is typed at its prompts, what C
/// shows and what it draws.
#[derive(Debug, Default)]
struct Step {
    key: String,
    typed: Vec<String>,
    shown: Vec<Shown>,
    draws: Vec<Draw>,
}

/// The steps of the trace. A `yn` digit and the keys after it are a count,
/// which ends with the letter `$`.
fn steps() -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    let mut menu: Vec<String> = Vec::new();
    for event in &oracle::load("purse").events {
        let counts = |s: &Step| {
            let digit = |t: &String| t.chars().all(|c| c.is_ascii_digit());
            s.typed.last().is_some_and(digit)
        };
        match event {
            TraceEvent::Cmd(c) => {
                let (how, what) = c.split_once(' ').unwrap();
                let last = steps.last_mut();
                match (how, last) {
                    ("key", Some(step)) if counts(step) => {
                        step.typed.last_mut().unwrap().push_str(what)
                    }
                    ("key", _) => steps.push(Step {
                        key: what.into(),
                        ..Step::default()
                    }),
                    ("ext", Some(step)) => step.key = what.into(),
                    (_, step) => step.unwrap().typed.push(what.into()),
                }
            }
            TraceEvent::Menu(line) if NOT_MODELLED.contains(&line.as_str()) => {}
            TraceEvent::Menu(line) => menu.push(line.clone()),
            TraceEvent::Ask(text) if menu.is_empty() => steps
                .last_mut()
                .unwrap()
                .shown
                .push(Shown::Ask(text.clone())),
            TraceEvent::Ask(text) => {
                let menu = Shown::Menu(std::mem::take(&mut menu), text.clone());
                steps.last_mut().unwrap().shown.push(menu);
            }
            TraceEvent::Msg(line) if line.starts_with("Count: ") => {}
            TraceEvent::Msg(line) => steps
                .last_mut()
                .unwrap()
                .shown
                .push(Shown::Msg(line.clone())),
            TraceEvent::Rng(draw) => steps.last_mut().unwrap().draws.push(draw.clone()),
            other => panic!("{other:?}"),
        }
        // the list of `I` has no prompt: the next key closes it
        if let (TraceEvent::Menu(line), false) = (event, menu.is_empty()) {
            if line.ends_with("gold pieces") && menu[0] == "Coins" && menu.len() == 2 {
                let list = Shown::Menu(std::mem::take(&mut menu), String::new());
                steps.last_mut().unwrap().shown.push(list);
            }
        }
    }
    steps
}

fn command(key: &str) -> Command {
    match key {
        "d" => Command::Drop,
        "t" => Command::Throw,
        "Q" => Command::Quiver,
        "w" => Command::Wield,
        "W" => Command::Wear,
        "P" => Command::PutOn,
        "adjust" => Command::Adjust,
        "C" => Command::Call,
        "q" => Command::Quaff,
        "e" => Command::Eat,
        "r" => Command::Read,
        "a" => Command::Apply,
        "I" => Command::InventType,
        "," => Command::Pickup,
        other => panic!("{other}"),
    }
}

/// What `typed` answers to `p`.
fn answer(p: &Prompt, typed: &str) -> Answer {
    match &p.kind {
        PromptKind::Menu { .. } => pick(p, typed),
        PromptKind::Direction => match typed {
            "l" => Answer::Direction(Direction::East),
            "." => Answer::Direction(Direction::None),
            "<" => Answer::Direction(Direction::Up),
            ">" => Answer::Direction(Direction::Down),
            _ => Answer::Cancel,
        },
        _ => match typed.strip_suffix('$').unwrap().parse() {
            Ok(count) => Answer::ItemCount('$', count),
            Err(_) => Answer::Item('$'),
        },
    }
}

/// Every prompt, menu, line and draw of the trace. The prompt C asks again has
/// what it said in front of it here.
// C: invent.c getobj, pickup.c query_category, dothrow.c throw_gold
#[test]
fn the_trace_purse_is_replayed() {
    let mut w = stage();
    let steps = steps();
    assert_eq!(steps.len(), 26);
    for step in steps {
        w.attach_tape(step.draws.clone());
        let mut s = session(w);
        let (cmd, mut answers) = (command(&step.key), Vec::new());
        let mut typed = step.typed.iter();
        let mut shown = Vec::new();
        loop {
            match s.command(cmd.clone(), &answers) {
                Reply::Ask(p) => {
                    let again = " You only have 67.  ";
                    let text = p.text.strip_prefix(again.trim_start()).map(String::from);
                    if let Some(text) = text {
                        shown.push(Shown::Msg(again.trim().into()));
                        shown.push(Shown::Ask(text));
                    } else {
                        shown.push(of_prompt(&p));
                    }
                    let Some(typed) = typed.next() else { break };
                    answers.push(answer(&p, typed));
                }
                done => {
                    // a refusal without words is an empty line
                    let said = said(done).into_iter().filter(|line| !line.is_empty());
                    shown.extend(said.map(Shown::Msg));
                    break;
                }
            }
        }
        assert_eq!(shown, step.shown, "{step:?}");
        w = s.world().clone();
        assert_eq!(w.tape_left(), 0, "{step:?}");
    }
    assert_eq!((w.player_gold, w.scheduler.turn), (95, 12));
}

/// Gold alone is a pack: what asks for something asks, and what cannot take
/// gold has nothing.
// C: invent.c getobj, dotypeinv; wield.c doquiver_core
#[test]
fn a_pack_of_gold_is_not_empty() {
    let mut w = hero();
    w.player_gold = 7;
    let mut s = session(w);
    let text = |s: &mut AgentSession, cmd| ask(s.command(cmd, &[])).text;
    assert_eq!(
        text(&mut s, Command::Drop),
        "What do you want to drop? [$ or ?*]"
    );
    assert_eq!(
        text(&mut s, Command::Quiver),
        "What do you want to ready? [$ or ?*]"
    );
    assert_eq!(
        text(&mut s, Command::Wield),
        "What do you want to wield? [- or ?*]"
    );
    let no_food = Messages::nothing_to("eat", Locale::En);
    assert_eq!(said(s.command(Command::Eat, &[])), [no_food]);
    // one class in one state: `I` lists it at once
    let list = ask(s.command(Command::InventType, &[]));
    let rows = vec!["Coins".into(), "7 gold pieces".into()];
    assert_eq!(of_prompt(&list), Shown::Menu(rows, String::new()));
    let p = ask(s.command(Command::Drop, &[]));
    let PromptKind::Item { all, .. } = &p.kind else {
        panic!("{p:?}")
    };
    let gold: Vec<_> = all.iter().map(|c| (c.letter, c.index, &*c.name)).collect();
    assert_eq!(gold, [('$', None, "7 gold pieces")]);
    assert!(s.inventory().is_empty(), "no item has an index");
}

/// All of the gold cannot be quivered yet, and a hero who takes off armor is
/// told that she does not wear gold.
// C: wield.c doquiver_core, do_wear.c dotakeoff
#[test]
fn gold_is_not_worn_and_not_yet_quivered() {
    let mut w = hero();
    w.player_gold = 7;
    let pid = w.player_id;
    for (kind, mask) in [
        (K::HELMET, nethacked_sim::WornMask::W_ARMH),
        (K::LEATHER_GLOVES, nethacked_sim::WornMask::W_ARMG),
    ] {
        let id = new_object(&mut w, kind, ItemLocation::CarriedBy(pid), Buc::Uncursed, 0);
        w.setworn(Some(id), mask);
    }
    w.find_ac();
    let mut s = session(w);
    let clock = |s: &AgentSession| {
        let w = s.world();
        let rng = serde_json::to_string(&w.rng).unwrap();
        (w.scheduler.turn, w.player_gold, w.arena.items.len(), rng)
    };
    let before = clock(&s);
    let gold = [Answer::Item('$')];
    let not_worn = Messages::not_wearing_that(Locale::En);
    assert_eq!(said(s.command(Command::TakeOff, &gold)), [not_worn]);
    let not_yet = Messages::not_yet(Locale::En);
    assert_eq!(said(s.command(Command::Quiver, &gold)), [not_yet]);
    assert_eq!(clock(&s), before);
}

/// The purse's row is that of an object of the class of coins: only a heading
/// has no class.
// C: invent.c display_pickinv
#[test]
fn the_row_of_the_gold_has_its_class() {
    let mut w = stage();
    w.player_gold = 30;
    let rows = session(w).inventory_rows();
    for row in &rows {
        assert_eq!(row.class.is_none(), row.heading, "{row:?}");
    }
    let gold = rows.iter().find(|r| r.letter.as_deref() == Some("$"));
    let gold = gold.unwrap();
    assert_eq!(gold.text, "30 gold pieces");
    assert_eq!(gold.class.as_deref(), Some("Coin"));
    assert_eq!(gold.glyph.as_deref(), Some("$"));
    // nothing is known of a curse, and no item has this index
    assert_eq!((gold.buc.as_deref(), gold.index), (None, None));
}

// C: hack.c check_capacity, ahead of getobj in doread, doapply, dozap and
// doengrave: no question, no time
#[test]
fn a_load_too_great_asks_nothing() {
    for command in [
        Command::Read,
        Command::Apply,
        Command::Zap,
        Command::Engrave,
    ] {
        let mut w = stage();
        w.player_gold = 300_000;
        let mut s = session(w);
        let turn = s.world().scheduler.turn;
        let reply = s.command(command.clone(), &[]);
        let Reply::Refused { message } = reply else {
            panic!("{command:?} asked: {reply:?}");
        };
        assert_eq!(message, "You can't do that while carrying so much stuff.");
        assert_eq!(s.world().scheduler.turn, turn);
    }
}

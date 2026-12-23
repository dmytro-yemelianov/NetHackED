//! A0a: save and restore through `AgentSession`.
//!
//! C reference: `save.c dosave`, `restore.c dorecover`, `allmain.c welcome`,
//! `role.c Hello`.

use nethacked_agent::{
    command_for_key, AgentSession, Answer, Command, PromptKind, Reply, SAVE_FORMAT_VERSION,
};
use nethacked_data::roles::{CharacterConfig, RoleId};
use nethacked_data::ruleset::{Ruleset, RulesetRef};
use nethacked_types::{Direction, Locale};
use serde_json::Value;

const DIRS: [Direction; 8] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
    Direction::NorthEast,
    Direction::SouthWest,
    Direction::NorthWest,
    Direction::SouthEast,
];

/// Step `i` of a fixed script: walks with a search every fifth step.
fn script(i: usize) -> Command {
    match i % 5 {
        4 => Command::Search,
        _ => Command::Move(DIRS[(i * 3) % 8]),
    }
}

fn run(s: &mut AgentSession, steps: std::ops::Range<usize>) {
    for i in steps {
        s.command(script(i), &[]);
    }
}

fn session(seed: u64) -> AgentSession {
    let mut s = AgentSession::new(seed).unwrap();
    s.set_locale(Locale::En).unwrap();
    s
}

fn saved(s: &mut AgentSession) -> Vec<u8> {
    match s.command(Command::Save, &[Answer::YesNo('y')]) {
        Reply::Saved { bytes } => bytes,
        other => panic!("expected Saved, got {other:?}"),
    }
}

fn observation(s: &AgentSession) -> Value {
    serde_json::to_value(s.get_observation()).unwrap()
}

fn envelope(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

fn restore_err(bytes: &[u8]) -> String {
    match AgentSession::restore(bytes) {
        Ok(_) => panic!("restore accepted bad input"),
        Err(message) => message,
    }
}

#[test]
fn save_then_restore_continues_identically() {
    let mut plain = session(42);
    run(&mut plain, 0..80);

    let mut first = session(42);
    run(&mut first, 0..40);
    let bytes = saved(&mut first);
    let (mut restored, _) = AgentSession::restore(&bytes).unwrap();
    assert_eq!(restored.messages(), first.messages());
    assert_eq!(restored.save_bytes(), first.save_bytes());

    run(&mut restored, 40..80);
    assert_eq!(observation(&restored), observation(&plain));
    assert_eq!(restored.messages(), plain.messages());
}

#[test]
fn save_asks_first() {
    assert_eq!(command_for_key('S'), Some(Command::Save));
    let mut s = session(42);
    let turn = s.get_observation().turn;
    match s.command(Command::Save, &[]) {
        Reply::Ask(p) => {
            assert_eq!(p.id, "yn_function:save");
            assert_eq!(p.text, "Really save?");
            assert_eq!(
                p.kind,
                PromptKind::YesNo {
                    choices: "yn".into()
                }
            );
        }
        other => panic!("expected Ask, got {other:?}"),
    }
    match s.command(Command::Save, &[Answer::YesNo('n')]) {
        Reply::Refused { message } => assert!(message.is_empty()),
        other => panic!("expected Refused, got {other:?}"),
    }
    let bytes = saved(&mut s);
    assert_eq!(s.get_observation().turn, turn);
    let env = envelope(&bytes);
    assert_eq!(env["magic"], "NetHackED-save");
    assert_eq!(env["format"], SAVE_FORMAT_VERSION);
    assert!(env["world"].is_object());
    assert!(env["session"]["ring"].is_array());
}

#[test]
fn restore_refuses_bad_input() {
    let mut s = session(42);
    run(&mut s, 0..5);
    let bytes = saved(&mut s);

    let truncated = restore_err(&bytes[..bytes.len() / 2]);
    assert!(!truncated.is_empty());

    let mut env = envelope(&bytes);
    env["format"] = Value::from(2);
    let format = restore_err(env.to_string().as_bytes());
    env["format"] = Value::from(SAVE_FORMAT_VERSION);
    env["magic"] = Value::from("NetHack-save");
    assert_eq!(restore_err(env.to_string().as_bytes()), format);

    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let random: Vec<u8> = (0..4096)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect();
    assert!(!restore_err(&random).is_empty());

    // The refusal speaks the save's language.
    s.set_locale(Locale::Uk).unwrap();
    let mut env = envelope(&s.save_bytes());
    env["format"] = Value::from(2);
    let uk = restore_err(env.to_string().as_bytes());
    assert!(!uk.is_empty());
    assert_ne!(uk, format);
}

#[test]
fn restore_names_the_missing_pack() {
    let rref = RulesetRef {
        id: "test-pack".into(),
        ..RulesetRef::vanilla()
    };
    let config = CharacterConfig::default();
    let s = AgentSession::new_with_ruleset(42, config, Ruleset::vanilla(), rref.clone()).unwrap();
    let bytes = s.save_bytes();
    assert!(restore_err(&bytes).contains("test-pack"));
    assert!(AgentSession::restore_with_ruleset(&bytes, Ruleset::vanilla(), &rref).is_ok());
}

#[test]
fn old_world_without_progress_loads() {
    let mut s = session(42);
    run(&mut s, 0..5);
    let mut env = envelope(&saved(&mut s));
    env["world"].as_object_mut().unwrap().remove("progress");
    assert!(AgentSession::restore(env.to_string().as_bytes()).is_ok());

    env.as_object_mut().unwrap().remove("session");
    let (restored, _) = AgentSession::restore(env.to_string().as_bytes()).unwrap();
    assert!(restored.messages().is_empty());
}

#[test]
fn restore_greets_welcome_back() {
    let greet = |name: &str, role, locale| {
        let config = CharacterConfig {
            name: name.into(),
            role,
            ..CharacterConfig::default()
        };
        let mut s = AgentSession::new_with_character(42, config).unwrap();
        s.set_locale(locale).unwrap();
        AgentSession::restore(&s.save_bytes()).unwrap().1
    };
    assert_eq!(
        greet("Conan", RoleId::Valkyrie, Locale::En),
        ["Velkommen Conan, the human Valkyrie, welcome back to NetHack!"]
    );
    assert_eq!(
        greet("Merlin", RoleId::Wizard, Locale::En),
        ["Hello Merlin, the human Wizard, welcome back to NetHack!"]
    );
    let uk = greet("Merlin", RoleId::Wizard, Locale::Uk);
    assert_eq!(uk.len(), 1);
    assert_eq!(
        uk[0],
        "Вітаю, Merlin — Маг (людина)! З поверненням до NetHack!"
    );
    assert_ne!(uk, greet("Merlin", RoleId::Wizard, Locale::En));
}

// C: allmain.c welcome, dungeon.c print_level_annotation: what she remembers and the name she gave
// the level outlive a save.
#[test]
fn a_save_keeps_the_overview() {
    let mut s = session(42);
    assert_eq!(command_for_key('\u{c1}'), Some(Command::Annotate));
    assert!(matches!(
        s.command(Command::Annotate, &[]),
        Reply::Done { .. }
    ));
    let name = [Answer::Text("the first".into())];
    s.command(Command::Answer, &name);
    let page = |s: &mut AgentSession| {
        let key = command_for_key('\u{f}').expect("^O");
        match s.command(key, &[]) {
            Reply::Ask(prompt) => prompt.kind,
            reply => panic!("{reply:?}"),
        }
    };
    let told = page(&mut s);
    let PromptKind::Page { lines } = &told else {
        panic!("{told:?}");
    };
    assert_eq!(lines[1], "   Level 1: \"the first\" <- You are here.");
    let (mut restored, greeting) = AgentSession::restore(&s.save_bytes()).unwrap();
    assert_eq!(greeting[1], "You remember this level as the first.");
    assert_eq!(page(&mut restored), told);
}

// C: save.c dosave: "Saving..." once the answer is yes, then "Be seeing
// you..." as the windows close.
#[test]
fn save_lines_are_c_words() {
    let mut s = session(42);
    saved(&mut s);
    assert_eq!(s.save_lines(), ["Saving...", "Be seeing you..."]);
    s.set_locale(Locale::Uk).unwrap();
    let uk = s.save_lines();
    assert_eq!(uk.len(), 2);
    assert!(uk.iter().all(|l| !l.is_empty()));
    assert_ne!(uk, ["Saving...", "Be seeing you..."]);
}

// C: end.c really_done ends the program; a finished game is never saved.
#[test]
fn no_save_after_the_end() {
    let mut s = session(5);
    run(&mut s, 0..3);
    s.world_mut().end_game(
        nethacked_sim::EndHow::Died,
        nethacked_sim::Killer::an("jackal"),
    );
    for answers in [&[][..], &[Answer::YesNo('y')][..]] {
        match s.command(Command::Save, answers) {
            Reply::Refused { message } => assert!(message.is_empty()),
            other => panic!("expected Refused, got {other:?}"),
        }
    }
}

// A save whose map is not C's 80x21 grid is refused like any other bad
// save, not opened.
#[test]
fn restore_refuses_a_broken_map() {
    let mut s = session(42);
    run(&mut s, 0..5);
    let bytes = saved(&mut s);
    let mut env = envelope(&bytes);
    env["format"] = Value::from(2);
    let refusal = restore_err(env.to_string().as_bytes());

    let mut env = envelope(&bytes);
    env["world"]["level"]["tiles"] = Value::Array(Vec::new());
    assert_eq!(restore_err(env.to_string().as_bytes()), refusal);

    let mut env = envelope(&bytes);
    let tiles = env["world"]["level"]["tiles"].as_array_mut().unwrap();
    for column in tiles.iter_mut() {
        column.as_array_mut().unwrap().truncate(10);
    }
    assert_eq!(restore_err(env.to_string().as_bytes()), refusal);
}

//! `F` as a command of the API (C cmd.c `do_fight`): it asks the way, then attacks there.

use nethacked_agent::command::{Answer, Command, PromptKind, Reply};
use nethacked_agent::keymap::{command_for_key, command_for_name, command_help};
use nethacked_agent::AgentSession;
use nethacked_types::{Direction, Locale};

#[test]
fn f_is_the_fight_command() {
    assert_eq!(command_for_key('F'), Some(Command::Fight));
    assert_eq!(command_for_name("fight"), Some(Command::Fight));
    for locale in [Locale::En, Locale::Uk] {
        assert!(!command_help(&Command::Fight, locale).is_empty());
    }
}

#[test]
fn it_asks_the_way_and_strikes_without_a_step() {
    let mut s = AgentSession::new(5).unwrap();
    let at = |s: &AgentSession| s.world().arena.actors[s.world().player_id].coord;
    let (here, turn) = (at(&s), s.world().scheduler.turn);
    let Reply::Ask(p) = s.command(Command::Fight, &[]) else {
        panic!("the way is asked")
    };
    assert_eq!(
        (p.id.as_str(), p.kind),
        ("getdir:fight", PromptKind::Direction)
    );
    for no in [Answer::Cancel, Answer::Direction(Direction::None)] {
        let reply = s.command(Command::Fight, &[no]);
        assert!(matches!(reply, Reply::Refused { .. }), "{reply:?}");
    }
    assert_eq!(s.world().scheduler.turn, turn);
    let reply = s.command(Command::Fight, &[Answer::Direction(Direction::East)]);
    assert!(matches!(reply, Reply::Done { .. }), "{reply:?}");
    assert_eq!(at(&s), here);
    assert!(s.world().scheduler.turn > turn);
}

/// A direction that is no step is refused in C's words (cmd.c rhack); the kick
/// says nothing (dokick.c dokick).
#[test]
fn f_without_a_step_says_why() {
    use Direction::{Down, None as Here, Up};
    let still = [
        "The 'F' prefix should be followed by a movement command.",
        "Після префікса 'F' має йти команда руху.",
    ];
    let vertical = [
        "The 'F' prefix should be followed by a movement command other than up or down.",
        "Після префікса 'F' має йти команда руху, але не вгору чи вниз.",
    ];
    for (i, locale) in [Locale::En, Locale::Uk].into_iter().enumerate() {
        let mut s = AgentSession::new(5).unwrap();
        s.set_locale(locale).unwrap();
        let mut said = |command, dir| match s.command(command, &[Answer::Direction(dir)]) {
            Reply::Refused { message } => message,
            other => panic!("{other:?}"),
        };
        for (dir, text) in [(Here, still[i]), (Up, vertical[i]), (Down, vertical[i])] {
            assert_eq!(said(Command::Fight, dir), text);
        }
        assert_eq!(said(Command::Kick, Here), "");
    }
}

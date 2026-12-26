//! M7a F1: the commands of magic and their questions, through the command API
//! and the text actions.

use nethacked_agent::{
    command_for_key, command_for_name, parse_new_game, ActionArgs, AgentSession, Command,
    PromptKind, Reply,
};
use nethacked_i18n::{Locale, Messages};

const LOCALES: [Locale; 2] = [Locale::En, Locale::Uk];

fn of_role(role: &'static str, locale: Locale) -> AgentSession {
    let config = parse_new_game(1, None, |k| (k == "role").then_some(role)).unwrap();
    let mut s = AgentSession::new_with_character(19, config).unwrap();
    s.set_dev(true);
    s.world_mut().locale = locale;
    s
}

/// The reply's prompt, or the lines it said.
fn lines(reply: &Reply) -> Vec<String> {
    match reply {
        Reply::Ask(p) => vec![p.text.clone()],
        Reply::Done { messages, .. } => messages.clone(),
        Reply::Refused { message } => vec![message.clone()],
        other => panic!("{other:?}"),
    }
}

#[test]
fn magic_keys_are_cs() {
    for (key, name, command) in [
        ('\u{ea}', "jump", Command::Jump),
        ('\u{f4}', "turn", Command::Turn),
        ('+', "showspells", Command::KnownSpells),
    ] {
        assert_eq!(command_for_key(key), Some(command.clone()));
        assert_eq!(command_for_name(name), Some(command));
    }
}

#[test]
fn a_wizard_lists_her_spells_with_level_school_failure_and_memory() {
    for locale in LOCALES {
        let mut s = of_role("wizard", locale);
        let said = lines(&s.command(Command::KnownSpells, &[]));
        let q = s.pending_question().expect("menu");
        assert!(q.rows.len() > 2, "{said:?} {q:?}");
        assert!(q.rows[0].text.ends_with("100%"), "{q:?}");
        assert_eq!(q.heads.len(), 1);
    }
}

#[test]
fn a_knight_is_asked_where_to_jump() {
    for locale in LOCALES {
        let mut s = of_role("knight", locale);
        s.command(Command::Jump, &[]);
        let Reply::Ask(prompt) = s.command(Command::Answer, &[]) else {
            panic!("no question");
        };
        assert!(matches!(prompt.kind, PromptKind::Position), "{prompt:?}");
    }
}

#[test]
fn turning_is_a_command_of_its_own() {
    let mut s = of_role("knight", Locale::En);
    let before = s.world().scheduler.turn;
    let said = lines(&s.command(Command::Turn, &[]));
    assert!(s.world().scheduler.turn > before, "{said:?}");
    assert!(!said.is_empty());
}

/// With polymorph control she is asked what to become (polyself.c
/// `polyself`), and the status shows the form, its hit points and its HD.
#[test]
fn the_status_shows_the_form_she_was_asked_for() {
    for locale in LOCALES {
        let mut s = of_role("wizard", locale);
        s.stage(
            r#"{"items":[{"name":"potion of polymorph","buc":"uncursed"}],
                "intrinsics":[{"prop":"PolymorphControl"}]}"#,
        )
        .unwrap();
        let potion = s.world().invent().len() - 1;
        let args = ActionArgs {
            index: Some(potion),
            ..ActionArgs::default()
        };
        s.step_named("quaff", &args).unwrap();
        let q = s.pending_question().expect("become what kind");
        let answer = ActionArgs {
            text: Some("jackal".into()),
            ..ActionArgs::default()
        };
        s.step_named("answer", &answer).unwrap();
        let status = s.status();
        let w = s.world();
        assert!(w.hero.upolyd(), "{q:?}");
        assert_eq!((status.hp, status.hpmax), (w.hero.mh, w.hero.mhmax));
        let hd = status.hd.expect("HD");
        let [one, two] = s.status_lines(80, false, false);
        let name = match locale {
            Locale::En => "Jackal",
            Locale::Uk => "Шакал",
        };
        assert!(one.contains(name), "{one}");
        assert!(
            two.contains(&format!(":{hd} ")) || two.ends_with(&format!(":{hd}")),
            "{two}"
        );
    }
}

// C: apply.c dorub
#[test]
fn a_form_without_hands_is_not_asked_what_to_rub() {
    for locale in LOCALES {
        let mut s = of_role("wizard", locale);
        let found = s
            .world()
            .ruleset
            .monsters
            .iter()
            .find(|d| d.name == "jackal");
        let id = found.and_then(|d| d.id).expect("a species of C");
        s.world_mut().hero.set_form(usize::from(id.0), 5, 100);
        let said = lines(&s.command(Command::Rub, &[]));
        assert_eq!(said, [Messages::cant_rub_without_hands(locale)]);
    }
}

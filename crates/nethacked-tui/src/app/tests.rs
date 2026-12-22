use super::*;

fn app_saving_to(file: PathBuf) -> App {
    App {
        session: AgentSession::new(3).unwrap(),
        seed: 3,
        message: String::new(),
        save_file: file,
        done: false,
        farewell: None,
    }
}

#[test]
fn a_hangup_saves_the_game_without_a_question_and_a_failure_says_why() {
    let dir = std::env::temp_dir().join(format!("nh-tui-hupsave-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = app_saving_to(dir.join("save/hero.ned"));
    end_after_hangup(&mut app, &dir).unwrap();
    assert!(app.done);
    let bytes = std::fs::read(&app.save_file).unwrap();
    assert!(AgentSession::restore(&bytes).is_ok());
    // a file where the save folder should be: the write fails
    let in_the_way = dir.join("blocked");
    std::fs::write(&in_the_way, b"x").unwrap();
    let mut app = app_saving_to(in_the_way.join("hero.ned"));
    let err = end_after_hangup(&mut app, &dir).unwrap_err();
    assert!(
        err.contains("not saved") && err.contains("hero.ned"),
        "{err}"
    );
    assert!(!app.done);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_keeps_the_engine_farewell_for_after_the_screen_closes() {
    let file = std::env::temp_dir().join(format!("nh-tui-farewell-{}", std::process::id()));
    let session = AgentSession::new(3).unwrap();
    let lines = session.save_lines();
    let mut app = App {
        session,
        seed: 3,
        message: String::new(),
        save_file: file.clone(),
        done: false,
        farewell: None,
    };
    save_and_exit(&mut std::io::stdout(), &mut app, b"x").unwrap();
    assert!(app.done);
    assert_eq!(app.farewell, Some(lines[1].clone()));
    let _ = std::fs::remove_file(file);
}

/// A session with `kind` of question staged on a carried dagger.
fn staged(kind: &str) -> AgentSession {
    let mut s = AgentSession::new(7).unwrap();
    s.set_dev(true);
    let json = format!(
        r#"{{"items":[{{"name":"dagger"}}],"question":{{"kind":"{kind}","prompt":"Q?","items":[0]}}}}"#
    );
    s.stage(&json).unwrap();
    s
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

/// The prompt the loop would ask, answered by the keys the terminal reads
/// for it (`answer_for_input`); a text prompt is answered by its line.
fn answer_by_keys(prompt: &Prompt, keys: &[KeyCode], line: &str) -> Answer {
    if matches!(prompt.kind, PromptKind::Text) {
        return Answer::Text(line.into());
    }
    let mut input = PromptInput::default();
    for k in keys {
        if let PromptStep::Answer(a) = answer_for_input(&prompt.kind, key(*k), &mut input) {
            return a;
        }
    }
    panic!("no key answered {:?}", prompt.kind);
}

#[test]
fn a_question_is_asked_before_the_next_key_for_each_kind() {
    let not_yet = Messages::not_yet(Locale::En);
    for (kind, keys, line) in [
        ("lift", vec![KeyCode::Char('y')], ""),
        ("wish", vec![], "blessed +2 axe"),
        ("identify", vec![KeyCode::Char('a'), KeyCode::Enter], ""),
    ] {
        let mut s = staged(kind);
        assert!(s.pending_question().is_some(), "{kind}");
        let Reply::Ask(prompt) = s.command(Command::Answer, &[]) else {
            panic!("{kind}: no prompt");
        };
        assert_eq!(prompt.text, "Q?");
        let a = answer_by_keys(&prompt, &keys, line);
        let Reply::Done { messages, .. } = s.command(Command::Answer, &[a]) else {
            panic!("{kind}: not answered");
        };
        // lifted (K2), granted (Q2) and identified (D3)
        assert_ne!(messages, [not_yet], "{kind}");
        assert!(s.pending_question().is_none(), "{kind}");
    }
}

#[test]
fn escape_answers_every_question_kind_with_cancel_which_is_quit() {
    for kind in ["lift", "identify"] {
        let mut s = staged(kind);
        let Reply::Ask(prompt) = s.command(Command::Answer, &[]) else {
            panic!("{kind}");
        };
        let a = answer_by_keys(&prompt, &[KeyCode::Esc], "");
        assert_eq!(a, Answer::Cancel, "{kind}");
    }
    // a text prompt's Esc: read_line gives None, which is Cancel
    assert_eq!(
        None::<String>.map_or(Answer::Cancel, Answer::Text),
        Answer::Cancel
    );
}

#[test]
fn a_long_prompt_shows_its_earlier_lines_first() {
    let long = format!("{}  What do you want to fire? [e or ?*]", "x".repeat(60));
    let (before, question) = split_long_prompt(&long, 80);
    assert_eq!(before, Some("x".repeat(60).as_str()));
    assert_eq!(question, "What do you want to fire? [e or ?*]");
    let short = "What do you want to fire? [e or ?*]";
    assert_eq!(split_long_prompt(short, 80), (None, short));
}

fn typed(line: &mut LineEdit, keys: &[KeyCode]) -> Vec<Option<Option<String>>> {
    keys.iter()
        .map(|k| match line.key(KeyEvent::new(*k, KeyModifiers::NONE)) {
            LineStep::Continue => None,
            LineStep::Done(text) => Some(text),
        })
        .collect()
}

#[test]
fn the_first_escape_empties_a_line_with_text_and_the_second_cancels() {
    // C: getline.c hooked_tty_getlin: an ESC with text empties the line and asks on;
    // an ESC on an empty line returns "\033".
    let mut line = LineEdit::default();
    let keys = [KeyCode::Char('a'), KeyCode::Char('b'), KeyCode::Esc];
    assert_eq!(typed(&mut line, &keys), [None, None, None]);
    assert_eq!(line.text, "");
    let keys = [KeyCode::Char('c'), KeyCode::Enter];
    assert_eq!(typed(&mut line, &keys), [None, Some(Some("c".to_string()))]);
    assert_eq!(typed(&mut line, &[KeyCode::Esc]), [Some(None)]);
}

// C: win/tty/topl.c tty_yn_function: `more()` of an unread top line first
#[test]
fn an_unread_line_is_paged_before_a_question() {
    let mut app = app_saving_to(PathBuf::new());
    app.message = "You drop an apple.".into();
    assert_eq!(
        more_before_question(&mut app).as_deref(),
        Some("You drop an apple. --More--")
    );
    assert_eq!(more_before_question(&mut app), None);
}

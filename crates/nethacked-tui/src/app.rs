//! The terminal's game loop: keys to commands on the engine's command API,
//! its prompts asked on the top line, its messages paged with `--More--`.

use crate::cursor::{position_step, PosStep};
use crate::endgame::run_end_flow;
use crate::keys::{local_key, LocalKey};
use crate::modals::{
    draw_menu_items, menu_page_lines, show_conducts_modal, show_help_modal, show_item_list,
    show_page,
};
use crate::prompts::{answer_for_input, key_char, PromptInput, PromptStep};
use crate::render::{render, toggle, top_width, SHOW_EXP, SHOW_TIME};
use crate::saves::write_save;
use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{Clear, ClearType},
};
use nethacked_agent::{
    command_for_key, command_for_name, pack_messages, unknown_command_text, AgentSession, Answer,
    Command, Prompt, PromptKind, Reply,
};
use nethacked_i18n::{t, Locale, Messages};
use nethacked_sim::Coord;
use std::io::{self, Stdout};
use std::path::PathBuf;

pub(crate) struct App {
    pub session: AgentSession,
    pub seed: u64,
    /// The text on the top line between commands.
    pub message: String,
    /// Where `Save` writes.
    pub save_file: PathBuf,
    /// The session is over (saved or ended): leave after this command.
    pub done: bool,
    /// The last line, printed after the screen closes (C `Be seeing you...`).
    pub farewell: Option<String>,
}

impl App {
    fn locale(&self) -> Locale {
        self.session.world().locale
    }

    fn is_dead(&self) -> bool {
        let w = self.session.world();
        w.arena.actors.get(w.player_id).is_none_or(|p| p.is_dead)
    }
}

/// The next key press; a resize clears the screen and redraws through `redraw`.
pub(crate) fn read_key(stdout: &mut Stdout) -> io::Result<KeyEvent> {
    loop {
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => return Ok(key),
            Event::Resize(..) => execute!(stdout, Clear(ClearType::All))?,
            _ => {}
        }
    }
}

/// Draw the map with `top` on the top line.
pub(crate) fn draw(stdout: &mut Stdout, app: &App, top: &str) -> io::Result<()> {
    render(stdout, &app.session, top, app.seed, None)
}

/// The game loop: draw, read a key, handle it, until the session is done.
pub(crate) fn run(stdout: &mut Stdout, app: &mut App) -> io::Result<()> {
    while !app.done {
        if app.is_dead() {
            run_end_flow(stdout, app)?;
            continue;
        }
        // C is blocked inside a question: ask it before the next key.
        if app.session.pending_question().is_some() {
            run_command(stdout, app, Command::Answer)?;
            continue;
        }
        draw(stdout, app, &app.message)?;
        let key = read_key(stdout)?;
        handle_key(stdout, app, key)?;
    }
    Ok(())
}

/// Key to local key or command. `Esc` at the top level does nothing.
fn handle_key(stdout: &mut Stdout, app: &mut App, key: KeyEvent) -> io::Result<()> {
    let Some(c) = key_char(key) else {
        return Ok(());
    };
    app.message.clear();
    if c == '\x03' {
        return run_command(stdout, app, Command::Quit);
    }
    if let Some(local) = local_key(c) {
        return run_local(stdout, app, local);
    }
    match command_for_key(c) {
        Some(cmd) => run_command(stdout, app, cmd),
        None => Ok(()),
    }
}

fn run_local(stdout: &mut Stdout, app: &mut App, local: LocalKey) -> io::Result<()> {
    match local {
        LocalKey::Help => show_help_modal(stdout, app.locale(), app.seed)?,
        LocalKey::Language => toggle_language(app),
        LocalKey::Extended => run_extended(stdout, app)?,
        LocalKey::ToggleTime => {
            toggle(&SHOW_TIME);
        }
        LocalKey::ToggleExp => {
            toggle(&SHOW_EXP);
        }
    }
    Ok(())
}

fn toggle_language(app: &mut App) {
    let new_loc = match app.locale() {
        Locale::Uk => Locale::En,
        _ => Locale::Uk,
    };
    let _ = app.session.set_locale(new_loc);
    app.message = t("tui.lang_switched", new_loc).into();
}

/// `#`: read a name, then run the command it names (C `doextcmd`).
fn run_extended(stdout: &mut Stdout, app: &mut App) -> io::Result<()> {
    let Some(line) = read_line(stdout, app, "#")? else {
        return Ok(());
    };
    let name = line.trim();
    match name {
        "" => {}
        "conduct" => show_conducts_modal(stdout, app.session.world())?,
        _ => match command_for_name(name) {
            Some(cmd) => run_command(stdout, app, cmd)?,
            None => app.message = unknown_command_text(name, app.locale()),
        },
    }
    Ok(())
}

/// Run `cmd`, answering its prompts in order, then show what it said.
fn run_command(stdout: &mut Stdout, app: &mut App, cmd: Command) -> io::Result<()> {
    match cmd {
        Command::Inventory => return show_inventory(stdout, app),
        Command::PrevMsg => return show_prev_messages(stdout, app),
        _ => {}
    }
    let mut answers = Vec::new();
    loop {
        match app.session.command(cmd.clone(), &answers) {
            Reply::Ask(prompt) => answers.push(ask_answer(stdout, app, &prompt)?),
            Reply::Done {
                messages,
                observation,
                ..
            } => {
                show_messages(stdout, app, &messages)?;
                if observation.is_game_over {
                    run_end_flow(stdout, app)?;
                }
                return Ok(());
            }
            Reply::Refused { message } => {
                app.message = message;
                return Ok(());
            }
            Reply::Saved { bytes } => return save_and_exit(stdout, app, &bytes),
            Reply::Ended(_) => {
                app.done = true;
                return Ok(());
            }
        }
    }
}

/// C `dosave`: write the engine's save, then leave. A failed write keeps the
/// game running and says why.
fn save_and_exit(stdout: &mut Stdout, app: &mut App, bytes: &[u8]) -> io::Result<()> {
    let lines = app.session.save_lines();
    // C: save.c dosave0 "Saving..." on the top line, "Be seeing you..." last.
    draw(stdout, app, lines.first().map_or("", String::as_str))?;
    match write_save(&app.save_file, bytes) {
        Ok(()) => {
            app.farewell = lines.get(1).cloned();
            app.done = true;
        }
        Err(e) => app.message = format!("{}: {e}", app.save_file.display()),
    }
    Ok(())
}

/// Show a step's lines as top-line pages; a page that ends in `--More--` waits
/// for a key, the last page stays on the top line.
pub(crate) fn show_messages(
    stdout: &mut Stdout,
    app: &mut App,
    lines: &[String],
) -> io::Result<()> {
    let pages = pack_messages(lines, top_width(), app.locale());
    app.message.clear();
    for (i, page) in pages.iter().enumerate() {
        if i + 1 == pages.len() {
            app.message = page.clone();
        } else {
            draw(stdout, app, page)?;
            read_key(stdout)?;
        }
    }
    Ok(())
}

/// C tty `^P` (`msg_window` single): each `^P` shows the next older line.
fn show_prev_messages(stdout: &mut Stdout, app: &mut App) -> io::Result<()> {
    let lines = app.session.messages();
    for line in lines.iter().rev() {
        draw(stdout, app, line)?;
        if key_char(read_key(stdout)?) != Some('\x10') {
            break;
        }
    }
    Ok(())
}

fn show_inventory(stdout: &mut Stdout, app: &App) -> io::Result<()> {
    let loc = app.locale();
    show_item_list(
        stdout,
        t("tui.inventory_title", loc),
        &app.session.inventory(),
        &app.session.empty_inventory_text(),
        loc,
    )
}

/// Ask one prompt on the top line until a key (or a line) answers it.
pub(crate) fn ask_answer(stdout: &mut Stdout, app: &App, prompt: &Prompt) -> io::Result<Answer> {
    match &prompt.kind {
        PromptKind::Text => {
            let line = read_line(stdout, app, &prompt.text)?;
            Ok(line.map_or(Answer::Cancel, Answer::Text))
        }
        PromptKind::Position => ask_position(stdout, app, &prompt.text),
        PromptKind::Page { lines } => {
            // A page may carry its title as the prompt text (`#enhance`).
            let mut all = Vec::new();
            if !prompt.text.is_empty() {
                all.push(prompt.text.clone());
            }
            all.extend(lines.iter().cloned());
            show_page(stdout, &all, &app.session.more_label())?;
            Ok(Answer::Cancel)
        }
        _ => ask_key(stdout, app, prompt),
    }
}

/// A prompt's text that is too long for the top line, cut where the engine
/// joined its lines (two spaces): what comes before the question, and the
/// question. C shows the earlier lines first, behind `--More--`.
fn split_long_prompt(text: &str, width: usize) -> (Option<&str>, &str) {
    if text.chars().count() < width {
        return (None, text);
    }
    match text.rsplit_once("  ") {
        Some((before, question)) => (Some(before), question),
        None => (None, text),
    }
}

/// The prompt as the top line shows it: the engine's text, then a yes/no
/// prompt's choices.
fn top_text(prompt: &Prompt) -> String {
    match &prompt.kind {
        PromptKind::YesNo { choices } => format!("{} [{}] ", prompt.text, choices),
        _ => prompt.text.clone(),
    }
}

fn ask_key(stdout: &mut Stdout, app: &App, prompt: &Prompt) -> io::Result<Answer> {
    let mut input = PromptInput::default();
    let full = top_text(prompt);
    let mut question = full.clone();
    if let (Some(before), rest) = split_long_prompt(&full, top_width()) {
        for page in pack_messages(&[before.to_string()], top_width(), app.locale()) {
            draw(stdout, app, &format!("{page} {}", app.session.more_label()))?;
            read_key(stdout)?;
        }
        question = rest.to_string();
    }
    loop {
        let mut top = question.clone();
        // C get_count echoes "Count: N" from the second digit on.
        if matches!(prompt.kind, PromptKind::Item { .. }) && input.count > 9 {
            top = Messages::count_prompt(input.count, app.locale());
        }
        draw(stdout, app, &top)?;
        if let PromptKind::Menu { items, .. } = &prompt.kind {
            input.per_page = menu_page_lines();
            draw_menu_items(stdout, items, &input.picked, input.page)?;
        }
        match answer_for_input(&prompt.kind, read_key(stdout)?, &mut input) {
            PromptStep::Answer(answer) => return Ok(answer),
            PromptStep::ShowCandidates => show_choices(stdout, app, prompt, false)?,
            PromptStep::ShowAll => show_choices(stdout, app, prompt, true)?,
            PromptStep::Ignore => {}
        }
    }
}

/// C `getpos`: a cursor on the map, starting on the hero.
fn ask_position(stdout: &mut Stdout, app: &App, text: &str) -> io::Result<Answer> {
    let world = app.session.world();
    let mut cursor = world
        .arena
        .actors
        .get(world.player_id)
        .map_or(Coord::new_unchecked(0, 0), |p| p.coord);
    loop {
        render(stdout, &app.session, text, app.seed, Some(cursor))?;
        match position_step(cursor, read_key(stdout)?) {
            PosStep::Moved(to) => cursor = to,
            PosStep::Picked(at) => return Ok(Answer::Position(at)),
            PosStep::Cancelled => return Ok(Answer::Cancel),
        }
    }
}

/// `?` and `*` of an item prompt: the items that fit, or all of them.
fn show_choices(stdout: &mut Stdout, app: &App, prompt: &Prompt, all: bool) -> io::Result<()> {
    if let PromptKind::Item {
        candidates,
        all: every,
        ..
    } = &prompt.kind
    {
        let items = if all { every } else { candidates };
        let empty = app.session.empty_inventory_text();
        show_item_list(stdout, &prompt.text, items, &empty, app.locale())?;
    }
    Ok(())
}

/// A line editor on the top line: Enter returns the text, Esc cancels.
fn read_line(stdout: &mut Stdout, app: &App, prompt: &str) -> io::Result<Option<String>> {
    let mut text = String::new();
    loop {
        draw(stdout, app, &format!("{prompt} {text}_"))?;
        let key = read_key(stdout)?;
        match key.code {
            KeyCode::Esc => return Ok(None),
            KeyCode::Enter => return Ok(Some(text)),
            KeyCode::Backspace => {
                text.pop();
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => text.push(c),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_keeps_the_engine_farewell_for_after_the_screen_closes() {
        let file = std::env::temp_dir().join(format!("nh-tui-save-{}", std::process::id()));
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
        if let PromptKind::Menu { items, .. } = &prompt.kind {
            input.picked = vec![false; items.len()];
        }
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
            if kind == "lift" {
                assert!(messages.iter().any(|m| m.contains("dagger")));
                assert!(s.pending_question().is_none());
                continue;
            }
            assert_eq!(messages, vec![not_yet.to_string()], "{kind}");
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
}

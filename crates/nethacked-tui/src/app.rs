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
use crate::questions::{
    answer_position, is_teleport_key, key_answer, position_question, takes_one_key, teleport,
    TELEPORT_NAME,
};
use crate::render::{render, toggle, top_width, SHOW_EXP, SHOW_TIME};
use crate::saves::write_save;
use crossterm::{
    event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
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
        match crate::input::read_event()? {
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
            if let Some(top) = more_before_question(app) {
                draw(stdout, app, &top)?;
                read_key(stdout)?;
            }
            answer_question(stdout, app)?;
            continue;
        }
        draw(stdout, app, &app.message)?;
        let key = read_key(stdout)?;
        handle_key(stdout, app, key)?;
    }
    Ok(())
}

/// The engine's pending question: a square on the map, else its prompt.
fn answer_question(stdout: &mut Stdout, app: &mut App) -> io::Result<()> {
    let Some((text, from)) = position_question(app.session.world()) else {
        return run_command(stdout, app, Command::Answer);
    };
    let picked = pick_position(stdout, app, &text, from)?;
    let lines = answer_position(&mut app.session, picked);
    show_step(stdout, app, &lines)
}

/// What a step outside the command API said, and the end if it was one.
fn show_step(stdout: &mut Stdout, app: &mut App, lines: &[String]) -> io::Result<()> {
    show_messages(stdout, app, lines)?;
    if app.session.get_observation().is_game_over {
        run_end_flow(stdout, app)?;
    }
    Ok(())
}

fn run_teleport(stdout: &mut Stdout, app: &mut App) -> io::Result<()> {
    let lines = teleport(&mut app.session);
    show_step(stdout, app, &lines)
}

/// C tty `yn_function` and `select_menu`: a line still unread on the top line is
/// shown with `--More--` before the question takes its place.
fn more_before_question(app: &mut App) -> Option<String> {
    let line = std::mem::take(&mut app.message);
    (!line.is_empty()).then(|| format!("{line} {}", app.session.more_label()))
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
    if is_teleport_key(c) {
        return run_teleport(stdout, app);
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
        TELEPORT_NAME => run_teleport(stdout, app)?,
        _ => match command_for_name(name) {
            Some(cmd) => run_command(stdout, app, cmd)?,
            None => app.message = unknown_command_text(name, app.locale()),
        },
    }
    Ok(())
}

/// Run `cmd`, answering its prompts in order, then show what it said.
fn run_command(stdout: &mut Stdout, app: &mut App, cmd: Command) -> io::Result<()> {
    if cmd == Command::PrevMsg {
        return show_prev_messages(stdout, app);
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

/// C `end_of_input` (cmd.c) after the terminal is gone: no drawing and no
/// question. A hero who is dead is not saved: the end flow runs without input
/// (`done_hangup`). Any other session is saved as `S` saves it, a pending
/// question with it. `Err` is what stderr says when the save failed.
pub(crate) fn end_after_hangup(app: &mut App, data_dir: &std::path::Path) -> Result<(), String> {
    if app.done {
        return Ok(());
    }
    let over = app.is_dead() || app.session.world().game_end().is_some();
    if over {
        crate::endgame::end_without_input(app, data_dir);
        return Ok(());
    }
    write_save(&app.save_file, &app.session.save_bytes()).map_err(|e| {
        format!(
            "nethacked: the terminal is gone and the game was not saved ({}): {e}",
            app.save_file.display()
        )
    })?;
    app.done = true;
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

/// Ask one prompt on the top line until a key (or a line) answers it.
pub(crate) fn ask_answer(stdout: &mut Stdout, app: &App, prompt: &Prompt) -> io::Result<Answer> {
    match &prompt.kind {
        PromptKind::Text if takes_one_key(app.session.world(), prompt) => {
            ask_one_key(stdout, app, &prompt.text)
        }
        PromptKind::Text => {
            let line = read_line(stdout, app, &prompt.text)?;
            Ok(line.map_or(Answer::Cancel, Answer::Text))
        }
        PromptKind::Position => ask_position(stdout, app, prompt),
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
        PromptKind::YesNo { choices } if choices.is_empty() => format!("{} ", prompt.text),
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
        input.per_page = menu_page_lines();
        if let Some(window) = input.menu(&prompt.kind) {
            draw_menu_items(stdout, window, app.locale())?;
        }
        let step = match answer_for_input(&prompt.kind, read_key(stdout)?, &mut input) {
            PromptStep::Search => {
                let line = read_line(stdout, app, &Messages::search_for(app.locale()))?;
                input.searched(line.as_deref())
            }
            step => step,
        };
        match step {
            PromptStep::Answer(answer) => return Ok(answer),
            PromptStep::ShowCandidates => show_choices(stdout, app, prompt, false)?,
            PromptStep::ShowAll => show_choices(stdout, app, prompt, true)?,
            PromptStep::Search | PromptStep::Ignore => {}
        }
    }
}

/// C `getdir`: the next key answers, with no Enter.
fn ask_one_key(stdout: &mut Stdout, app: &App, text: &str) -> io::Result<Answer> {
    loop {
        draw(stdout, app, &format!("{text} "))?;
        if let Some(answer) = key_answer(read_key(stdout)?) {
            return Ok(answer);
        }
    }
}

/// C `getpos` of a command's prompt.
fn ask_position(stdout: &mut Stdout, app: &App, prompt: &Prompt) -> io::Result<Answer> {
    let start = app.session.cursor_start(&prompt.id);
    let picked = pick_position(stdout, app, &prompt.text, start)?;
    Ok(picked.map_or(Answer::Cancel, Answer::Position))
}

/// C `getpos`: a cursor on the map from `cursor`; `None` for an escape.
fn pick_position(
    stdout: &mut Stdout,
    app: &App,
    text: &str,
    mut cursor: Coord,
) -> io::Result<Option<Coord>> {
    loop {
        render(stdout, &app.session, text, app.seed, Some(cursor))?;
        match position_step(cursor, read_key(stdout)?) {
            PosStep::Moved(to) => cursor = to,
            PosStep::Picked(at) => return Ok(Some(at)),
            PosStep::Cancelled => return Ok(None),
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

/// The text of a line editor and what one key does to it.
#[derive(Default)]
struct LineEdit {
    text: String,
}

enum LineStep {
    Continue,
    /// Enter gives the text, an Esc on an empty line gives `None`.
    Done(Option<String>),
}

impl LineEdit {
    fn key(&mut self, key: KeyEvent) -> LineStep {
        match key.code {
            // C: getline.c hooked_tty_getlin: ESC with text empties the line and asks on.
            KeyCode::Esc if self.text.is_empty() => return LineStep::Done(None),
            KeyCode::Esc => self.text.clear(),
            KeyCode::Enter => return LineStep::Done(Some(std::mem::take(&mut self.text))),
            KeyCode::Backspace => {
                self.text.pop();
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => self.text.push(c),
            _ => {}
        }
        LineStep::Continue
    }
}

/// A line editor on the top line: Enter returns the text, Esc empties it, Esc on an empty line cancels.
fn read_line(stdout: &mut Stdout, app: &App, prompt: &str) -> io::Result<Option<String>> {
    let mut line = LineEdit::default();
    loop {
        draw(stdout, app, &format!("{prompt} {}_", line.text))?;
        if let LineStep::Done(text) = line.key(read_key(stdout)?) {
            return Ok(text);
        }
    }
}

#[cfg(test)]
mod tests;

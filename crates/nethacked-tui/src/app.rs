//! The terminal's game loop: keys to commands on the engine's command API,
//! its prompts asked on the top line, its messages paged with `--More--`.

use crate::cursor::{position_step, PosStep};
use crate::keys::{confirm_quit_answer, local_key, map_ukrainian_key, LocalKey};
use crate::modals::{
    draw_menu_items, show_conducts_modal, show_enhance_modal, show_help_modal, show_item_list,
    show_page,
};
use crate::prompts::{answer_for_key, key_char, PromptStep};
use crate::render::{render, top_width};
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
use nethacked_i18n::{t, Locale};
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
}

/// Whether the loop goes on.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Flow {
    Continue,
    Quit,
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
fn read_key(stdout: &mut Stdout) -> io::Result<KeyEvent> {
    loop {
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => return Ok(key),
            Event::Resize(..) => execute!(stdout, Clear(ClearType::All))?,
            _ => {}
        }
    }
}

/// Draw the map with `top` on the top line.
fn draw(stdout: &mut Stdout, app: &App, top: &str) -> io::Result<()> {
    render(stdout, &app.session, top, app.seed, None)
}

/// The game loop: draw, read a key, handle it, until a quit.
pub(crate) fn run(stdout: &mut Stdout, app: &mut App) -> io::Result<()> {
    loop {
        draw(stdout, app, &app.message)?;
        let key = read_key(stdout)?;
        let flow = if app.is_dead() {
            handle_dead(app, key)
        } else {
            handle_key(stdout, app, key)?
        };
        if flow == Flow::Quit || app.done {
            return Ok(());
        }
    }
}

/// After death only a quit key does anything.
fn handle_dead(app: &mut App, key: KeyEvent) -> Flow {
    app.message = t("tui.died", app.locale()).into();
    let quit = key.code == KeyCode::Esc
        || key.modifiers.contains(KeyModifiers::CONTROL)
        || matches!(key.code, KeyCode::Char(c) if map_ukrainian_key(c) == 'q');
    if quit {
        Flow::Quit
    } else {
        Flow::Continue
    }
}

/// Key to local key or command. `Esc` at the top level does nothing.
fn handle_key(stdout: &mut Stdout, app: &mut App, key: KeyEvent) -> io::Result<Flow> {
    let Some(c) = key_char(key) else {
        return Ok(Flow::Continue);
    };
    app.message.clear();
    if let Some(local) = local_key(c) {
        return run_local(stdout, app, local);
    }
    if let Some(cmd) = command_for_key(c) {
        run_command(stdout, app, cmd)?;
    }
    Ok(Flow::Continue)
}

fn run_local(stdout: &mut Stdout, app: &mut App, local: LocalKey) -> io::Result<Flow> {
    match local {
        LocalKey::Help => show_help_modal(stdout, app.locale(), app.seed)?,
        LocalKey::Language => toggle_language(app),
        LocalKey::Extended => run_extended(stdout, app)?,
        LocalKey::Quit => return confirm_quit(stdout, app),
    }
    Ok(Flow::Continue)
}

fn toggle_language(app: &mut App) {
    let new_loc = match app.locale() {
        Locale::Uk => Locale::En,
        _ => Locale::Uk,
    };
    let _ = app.session.set_locale(new_loc);
    app.message = t("tui.lang_switched", new_loc).into();
}

fn confirm_quit(stdout: &mut Stdout, app: &App) -> io::Result<Flow> {
    draw(stdout, app, t("tui.quit_prompt", app.locale()))?;
    let answer = read_key(stdout)?;
    Ok(if confirm_quit_answer(answer) {
        Flow::Quit
    } else {
        Flow::Continue
    })
}

/// `#`: read a name, then run the command it names (C `doextcmd`).
fn run_extended(stdout: &mut Stdout, app: &mut App) -> io::Result<()> {
    let Some(line) = read_line(stdout, app, "#")? else {
        return Ok(());
    };
    let name = line.trim();
    match name {
        "" => {}
        "enhance" => show_enhance_modal(stdout, app.session.world_mut())?,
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
            Reply::Done { messages, .. } => return show_messages(stdout, app, &messages),
            Reply::Refused { message } => {
                app.message = message;
                return Ok(());
            }
            Reply::Saved { bytes } => return save_and_exit(app, &bytes),
            Reply::Ended(_) => {
                app.done = true;
                return Ok(());
            }
        }
    }
}

/// C `dosave`: write the engine's save, then leave. A failed write keeps the
/// game running and says why.
fn save_and_exit(app: &mut App, bytes: &[u8]) -> io::Result<()> {
    match write_save(&app.save_file, bytes) {
        Ok(()) => app.done = true,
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
fn ask_answer(stdout: &mut Stdout, app: &App, prompt: &Prompt) -> io::Result<Answer> {
    match &prompt.kind {
        PromptKind::Text => {
            let line = read_line(stdout, app, &prompt.text)?;
            Ok(line.map_or(Answer::Cancel, Answer::Text))
        }
        PromptKind::Position => ask_position(stdout, app, &prompt.text),
        PromptKind::Page { lines } => {
            show_page(stdout, lines, &app.session.more_label())?;
            Ok(Answer::Cancel)
        }
        _ => ask_key(stdout, app, prompt),
    }
}

fn ask_key(stdout: &mut Stdout, app: &App, prompt: &Prompt) -> io::Result<Answer> {
    let top = match &prompt.kind {
        PromptKind::YesNo { choices } => format!("{} [{}] ", prompt.text, choices),
        _ => prompt.text.clone(),
    };
    loop {
        draw(stdout, app, &top)?;
        if let PromptKind::Menu { items, .. } = &prompt.kind {
            draw_menu_items(stdout, items)?;
        }
        match answer_for_key(&prompt.kind, read_key(stdout)?) {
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

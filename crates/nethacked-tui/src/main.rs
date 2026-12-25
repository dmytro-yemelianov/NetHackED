//! NetHackED Terminal User Interface (TUI).
//!
//! Classic ASCII 80x21 NetHack presentation layer running directly on Crossterm.
//! The terminal holds no game rules: it sends commands to the engine's command
//! API (`AgentSession::command`) and draws what comes back.

use crate::app::{end_after_hangup, run, show_messages, App};
use crate::args::{parse_args, TuiArgs};
use crate::chargen::choose;
use crossterm::{
    cursor::{Hide, Show},
    execute,
    terminal::{
        disable_raw_mode, enable_raw_mode, Clear, ClearType, EnterAlternateScreen,
        LeaveAlternateScreen,
    },
};
use nethacked_agent::{AgentSession, Chooser};
use nethacked_data::ruleset::{Ruleset, RulesetRef};
use std::io::{self, stdout, Stdout};
use std::sync::Arc;

mod app;
mod args;
mod chargen;
mod cursor;
mod endgame;
#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod headless_tests;
mod input;
mod keys;
#[cfg(test)]
mod level_tests;
mod modals;
mod pager;
mod prompts;
#[cfg(test)]
mod question_tests;
mod render;
mod saves;

struct TerminalGuard;

impl TerminalGuard {
    pub fn new(stdout: &mut Stdout) -> io::Result<Self> {
        enable_raw_mode()?;
        if let Err(e) = execute!(stdout, EnterAlternateScreen, Hide) {
            let _ = disable_raw_mode();
            return Err(e);
        }
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let mut stdout = stdout();
        let _ = execute!(stdout, Show, LeaveAlternateScreen);
        let _ = disable_raw_mode();
    }
}

use std::io::Write as _;

fn fail(msg: impl std::fmt::Display) -> ! {
    // After a hangup stderr can be the terminal that is gone: eprintln! would panic (101).
    let _ = writeln!(std::io::stderr(), "{msg}");
    std::process::exit(1);
}

/// The ruleset of `--pack`, or vanilla.
fn load_ruleset(args: &TuiArgs) -> (Arc<Ruleset>, RulesetRef) {
    let Some(path) = &args.pack_path else {
        return (Ruleset::vanilla(), RulesetRef::vanilla());
    };
    if !path.is_dir() {
        return nethacked_pack::load_nhpack(path)
            .unwrap_or_else(|e| fail(format!("error loading pack {}: {e}", path.display())));
    }
    let (nhpack, _report) = nethacked_pack::build(path)
        .unwrap_or_else(|e| fail(format!("error building pack {}: {e}", path.display())));
    let mut ruleset = nhpack.ruleset;
    ruleset.reindex();
    let rref = RulesetRef {
        id: nhpack.manifest.id,
        version: nhpack.manifest.version,
        hash: nhpack.hash,
    };
    (Arc::new(ruleset), rref)
}

/// Installed before the guard so a panic anywhere restores the terminal first.
fn install_panic_hook() {
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), Show, LeaveAlternateScreen);
        prev_hook(info);
    }));
}

/// A session and the lines it greets with.
type Greeted = (AgentSession, Vec<String>);

/// The saved game of `save_file`, deleted once read; `None` without one. `Err` is the
/// engine's message for a save it refused; the file stays.
fn restore_session(
    ruleset: Arc<Ruleset>,
    ruleset_ref: &RulesetRef,
    save_file: &std::path::Path,
) -> io::Result<Option<Result<Greeted, String>>> {
    let Ok(bytes) = std::fs::read(save_file) else {
        return Ok(None);
    };
    let restored = AgentSession::restore_with_ruleset(&bytes, ruleset, ruleset_ref);
    if restored.is_ok() {
        std::fs::remove_file(save_file)?;
    }
    Ok(Some(restored.map(at_host_time)))
}

/// A new game of the character chosen, greeted.
fn new_session(
    args: &TuiArgs,
    mut session: AgentSession,
) -> io::Result<(AgentSession, Vec<String>)> {
    let _ = session.set_locale(args.locale);
    session.set_dev(args.dev);
    if let Some(json) = args.stage.as_deref().filter(|_| args.dev) {
        session.stage(json).map_err(io::Error::other)?;
    }
    let greeting = session.welcome();
    Ok(at_host_time((session, greeting)))
}

/// What comes of the start of the game.
enum Start {
    Play(Box<AgentSession>, Vec<String>),
    /// A saved game the engine refused.
    Refused(String),
    /// She left the choice.
    Left,
}

/// The saved game of her name, else the game of the character she chooses.
fn open_session(
    stdout: &mut Stdout,
    args: &TuiArgs,
    ruleset: Arc<Ruleset>,
    ruleset_ref: RulesetRef,
    save_file: &std::path::Path,
) -> io::Result<Start> {
    if let Some(restored) = restore_session(ruleset.clone(), &ruleset_ref, save_file)? {
        return Ok(match restored {
            Ok((session, greeting)) => Start::Play(Box::new(session), greeting),
            Err(message) => Start::Refused(message),
        });
    }
    let pet = args.pet.unwrap_or_default();
    let picks = Default::default();
    let mut chooser = Chooser::new(args.seed, &args.name, pet, picks, args.locale);
    if !choose(stdout, &mut chooser, args.locale)? {
        return Ok(Start::Left);
    }
    let session = chooser.into_session(ruleset, ruleset_ref);
    let session = session.ok_or_else(|| io::Error::other("no character"))?;
    let session = session.map_err(io::Error::other)?;
    let (session, greeting) = new_session(args, session)?;
    Ok(Start::Play(Box::new(session), greeting))
}

/// The session starts at the host's time: C says its lines of the moon and of
/// Friday the 13th after the greeting.
// C: allmain.c moveloop_preamble
fn at_host_time(
    (mut session, mut greeting): (AgentSession, Vec<String>),
) -> (AgentSession, Vec<String>) {
    greeting.extend(session.start_host_clock());
    (session, greeting)
}

/// The part of `-u Name-Rol-rac` that names her and her save.
// C: role.c plnamesuffix
fn saved_name(name: &str) -> &str {
    name.split('-').next().unwrap_or_default()
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let tui_args = parse_args(&args).unwrap_or_else(|msg| fail(msg));
    let (ruleset, ruleset_ref) = load_ruleset(&tui_args);
    install_panic_hook();
    // Before the terminal changes: a hangup during the start-up is caught too.
    input::install()?;

    let mut farewell = None;
    let mut not_saved = None;
    let refused = {
        let mut stdout = stdout();
        let _guard = TerminalGuard::new(&mut stdout)?;
        let save_file = saves::save_path(&saves::data_dir(), saved_name(&tui_args.name));
        let start = open_session(&mut stdout, &tui_args, ruleset, ruleset_ref, &save_file);
        match start {
            // The terminal is gone before the game: nothing to save.
            Err(e) if input::is_gone(&e) => return Ok(()),
            Err(e) => return Err(e),
            Ok(Start::Left) => return Ok(()),
            Ok(Start::Refused(message)) => Some(message),
            Ok(Start::Play(session, greeting)) => {
                let mut session = *session;
                execute!(stdout, Clear(ClearType::All))?;
                endgame::set_context(&mut session, &saves::data_dir());
                let mut app = App {
                    session,
                    seed: tui_args.seed,
                    message: String::new(),
                    save_file,
                    done: false,
                    farewell: None,
                };
                let played = show_messages(&mut stdout, &mut app, &greeting)
                    .and_then(|()| run(&mut stdout, &mut app));
                match played {
                    Ok(()) => farewell = app.farewell.take(),
                    Err(e) if input::is_gone(&e) => {
                        not_saved = end_after_hangup(&mut app, &saves::data_dir()).err()
                    }
                    Err(e) => return Err(e),
                }
                None
            }
        }
    };
    if let Some(message) = refused.or(not_saved) {
        fail(message);
    }
    if let Some(line) = farewell {
        println!("{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminal_session_starts_at_the_hosts_time() {
        let session = AgentSession::new(3).unwrap();
        let (session, _) = at_host_time((session, Vec::new()));
        assert!(session.world().clock.now.is_some());
    }
}

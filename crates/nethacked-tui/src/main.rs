//! NetHackED Terminal User Interface (TUI).
//!
//! Classic ASCII 80x21 NetHack presentation layer running directly on Crossterm.
//! The terminal holds no game rules: it sends commands to the engine's command
//! API (`AgentSession::command`) and draws what comes back.

use crate::app::{run, welcome, App};
use crate::args::{parse_args, TuiArgs};
use crate::chargen::select_character;
use crossterm::{
    cursor::{Hide, Show},
    execute,
    terminal::{
        disable_raw_mode, enable_raw_mode, Clear, ClearType, EnterAlternateScreen,
        LeaveAlternateScreen,
    },
};
use nethacked_agent::AgentSession;
use nethacked_data::ruleset::{Ruleset, RulesetRef};
use std::io::{self, stdout, Stdout};
use std::sync::Arc;

mod app;
mod args;
mod chargen;
mod cursor;
mod keys;
mod modals;
mod pager;
mod prompts;
mod render;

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

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("{msg}");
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

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let tui_args = parse_args(&args).unwrap_or_else(|msg| fail(msg));
    let (ruleset, ruleset_ref) = load_ruleset(&tui_args);
    install_panic_hook();

    let mut stdout = stdout();
    let _guard = TerminalGuard::new(&mut stdout)?;
    let Some(config) = select_character(&mut stdout, tui_args.locale, &ruleset)? else {
        return Ok(());
    };
    execute!(stdout, Clear(ClearType::All))?;

    let message = welcome(&config.name, tui_args.locale);
    let mut session = AgentSession::new_with_ruleset(tui_args.seed, config, ruleset, ruleset_ref)
        .map_err(io::Error::other)?;
    let _ = session.set_locale(tui_args.locale);
    let mut app = App {
        session,
        seed: tui_args.seed,
        message,
    };
    run(&mut stdout, &mut app)
}

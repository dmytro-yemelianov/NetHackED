//! NetHackED Terminal User Interface (TUI).
//!
//! Classic ASCII 80x21 NetHack presentation layer running directly on Crossterm.
//! Fully supports canonical subsystems: 12 Traps, #enhance Skill Tree,
//! #conduct Voluntary Conduct Tracker, Quivers & Ranged Firing, Steeds/Riding,
//! Status Afflictions (Petrification, Sliming, Polymorph), and screen-centered layouts.

use crate::args::parse_args;
use crate::chargen::select_character;
use crate::keys::{
    confirm_quit_answer, handle_key, is_cancel, map_ukrainian_key, InventoryPurpose, KeyContext,
    KeyOutcome,
};
use crate::modals::{
    prompt_direction, show_conducts_modal, show_enhance_modal, show_help_modal,
    show_inventory_modal,
};
use crate::render::{render, screen_offsets};
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{
        disable_raw_mode, enable_raw_mode, Clear, ClearType, EnterAlternateScreen,
        LeaveAlternateScreen,
    },
};
use nethacked_agent::commands::ZAP_ENERGY;
use nethacked_i18n::{t, Locale, Messages};
use nethacked_sim::{ActionAst, Coord, Direction, DoorState, GameEvent, SimulationWorld, Tile};
use std::io::{self, stdout, Stdout};
mod args;
mod chargen;
mod keys;
mod modals;
mod pager;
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

/// First adjacent door in the given state, scanning compass directions.
fn adjacent_door(world: &SimulationWorld, from: Coord, want: DoorState) -> Option<Coord> {
    Direction::all_compass().iter().find_map(|&d| {
        from.step(d).filter(
            |&c| matches!(world.level.get_tile(c), Tile::Door { state, .. } if *state == want),
        )
    })
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let tui_args = match parse_args(&args) {
        Ok(a) => a,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(1);
        }
    };
    let seed = tui_args.seed;

    let (ruleset, ruleset_ref) = if let Some(ref path) = tui_args.pack_path {
        if path.is_dir() {
            match nethacked_pack::build(path) {
                Ok((nhpack, _report)) => {
                    let mut ruleset = nhpack.ruleset;
                    ruleset.reindex();
                    let ruleset_ref = nethacked_data::ruleset::RulesetRef {
                        id: nhpack.manifest.id,
                        version: nhpack.manifest.version,
                        hash: nhpack.hash,
                    };
                    (std::sync::Arc::new(ruleset), ruleset_ref)
                }
                Err(e) => {
                    eprintln!("error building pack {}: {e}", path.display());
                    std::process::exit(1);
                }
            }
        } else {
            match nethacked_pack::load_nhpack(path) {
                Ok(res) => res,
                Err(e) => {
                    eprintln!("error loading pack {}: {e}", path.display());
                    std::process::exit(1);
                }
            }
        }
    } else {
        (
            nethacked_data::ruleset::Ruleset::vanilla(),
            nethacked_data::ruleset::RulesetRef::vanilla(),
        )
    };

    // Installed before the guard so a panic anywhere restores the terminal first.
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), Show, LeaveAlternateScreen);
        prev_hook(info);
    }));

    let mut stdout = stdout();
    let _guard = TerminalGuard::new(&mut stdout)?;

    let config = match select_character(&mut stdout, tui_args.locale, &ruleset)? {
        Some(cfg) => cfg,
        None => return Ok(()),
    };
    execute!(stdout, Clear(ClearType::All))?;

    let char_name = config.name.clone();
    let mut world = SimulationWorld::new_with_character_and_ruleset(
        tui_args.seed,
        config,
        ruleset,
        ruleset_ref,
    );
    world.set_locale(tui_args.locale);
    let mut message = Messages::tui_welcome(&char_name, tui_args.locale);
    let mut last_dir = Direction::East;

    loop {
        render(&mut stdout, &world, &message, tui_args.seed)?;

        let ev = event::read()?;
        if let Event::Resize(..) = ev {
            // Redraw from scratch at the new size (offsets are recomputed in render).
            execute!(stdout, Clear(ClearType::All))?;
            continue;
        }
        if let Event::Key(key) = ev {
            if key.kind != KeyEventKind::Press {
                continue;
            }

            let code = match key.code {
                KeyCode::Char(c) => KeyCode::Char(map_ukrainian_key(c)),
                other => other,
            };

            let player_opt = world.arena.actors.get(world.player_id).cloned();
            let Some(player) = player_opt else {
                break;
            };
            if player.is_dead {
                message = t("tui.died", world.locale).into();
                if matches!(
                    handle_key(
                        key,
                        &KeyContext {
                            player: player.coord,
                            last_dir,
                        }
                    ),
                    KeyOutcome::ConfirmQuit
                ) || code == KeyCode::Char('q')
                {
                    break;
                }
                continue;
            }

            let outcome = handle_key(
                key,
                &KeyContext {
                    player: player.coord,
                    last_dir,
                },
            );
            let action =
                match outcome {
                    KeyOutcome::Quit => break,
                    KeyOutcome::ConfirmQuit => {
                        let (ox, oy) = screen_offsets();
                        execute!(
                            stdout,
                            MoveTo(ox, oy),
                            Clear(ClearType::CurrentLine),
                            SetForegroundColor(Color::Yellow),
                            Print(t("tui.quit_prompt", world.locale)),
                            ResetColor
                        )?;
                        let quit = loop {
                            if let Event::Key(ans) = event::read()? {
                                if ans.kind == KeyEventKind::Press {
                                    break confirm_quit_answer(ans);
                                }
                            }
                        };
                        if quit {
                            break;
                        }
                        message = String::new();
                        None
                    }
                    KeyOutcome::OpenHelp => {
                        show_help_modal(&mut stdout, world.locale, seed)?;
                        None
                    }
                    KeyOutcome::ToggleLanguage => {
                        let new_loc = if world.locale == Locale::Uk {
                            Locale::En
                        } else {
                            Locale::Uk
                        };
                        world.set_locale(new_loc);
                        message = t("tui.lang_switched", new_loc).into();
                        None
                    }
                    KeyOutcome::Act(act) => {
                        if let ActionAst::Move(d) = &act {
                            last_dir = *d;
                        }
                        Some(act)
                    }
                    KeyOutcome::ViewInventory => {
                        let _ = show_inventory_modal(&mut stdout, &world)?;
                        None
                    }
                    KeyOutcome::ExtendedCommand => {
                        let (ox, oy) = screen_offsets();
                        execute!(
                            stdout,
                            MoveTo(ox, oy),
                            Clear(ClearType::CurrentLine),
                            SetForegroundColor(Color::Yellow),
                            Print(t("tui.ext_prompt", world.locale)),
                            ResetColor
                        )?;
                        if let Event::Key(ext_key) = event::read()? {
                            if ext_key.kind == KeyEventKind::Press && !is_cancel(&ext_key) {
                                let ext_code = match ext_key.code {
                                    KeyCode::Char(c) => KeyCode::Char(map_ukrainian_key(c)),
                                    other => other,
                                };
                                match ext_code {
                                    KeyCode::Char('e') => {
                                        show_enhance_modal(&mut stdout, &mut world)?;
                                    }
                                    KeyCode::Char('c') => {
                                        show_conducts_modal(&mut stdout, &world)?;
                                    }
                                    _ => {}
                                }
                            }
                        }
                        None
                    }
                    KeyOutcome::OpenEnhance => {
                        show_enhance_modal(&mut stdout, &mut world)?;
                        None
                    }
                    KeyOutcome::OpenConducts => {
                        show_conducts_modal(&mut stdout, &world)?;
                        None
                    }
                    KeyOutcome::PromptFire => {
                        let prompt_text = t("tui.fire_prompt", world.locale);
                        prompt_direction(&mut stdout, prompt_text)?.map(ActionAst::Fire)
                    }
                    KeyOutcome::OpenInventory(InventoryPurpose::Quiver) => {
                        if let Some(item_id) = show_inventory_modal(&mut stdout, &world)? {
                            world.hero.quivered_item = Some(item_id);
                            let item_name = world
                                .arena
                                .items
                                .get(item_id)
                                .map(|i| i.name.as_str())
                                .unwrap_or("item");
                            message = Messages::quiver_success(item_name, world.locale);
                        }
                        None
                    }
                    KeyOutcome::OpenInventory(InventoryPurpose::Quaff) => {
                        // The action takes an index into the carried-items list.
                        show_inventory_modal(&mut stdout, &world)?.and_then(|item_id| {
                            world
                                .arena
                                .items_carried_by(world.player_id)
                                .iter()
                                .position(|&i| i == item_id)
                                .map(ActionAst::Quaff)
                        })
                    }
                    KeyOutcome::OpenInventory(_) => None,
                    KeyOutcome::ToggleMount => {
                        if world.hero.mount.is_some() {
                            Some(ActionAst::Dismount)
                        } else {
                            let adj_steed = Direction::all_compass().iter().find_map(|&d| {
                                player.coord.step(d).and_then(|c| world.actor_at(c))
                            });
                            adj_steed.map(ActionAst::Mount)
                        }
                    }
                    KeyOutcome::PromptZap => {
                        let prompt_text = t("tui.zap_prompt", world.locale);
                        let dir = prompt_direction(&mut stdout, prompt_text)?.unwrap_or(last_dir);
                        Some(ActionAst::ZapWand {
                            dir,
                            energy: ZAP_ENERGY,
                        })
                    }
                    KeyOutcome::OpenDoor => adjacent_door(&world, player.coord, DoorState::Closed)
                        .map(ActionAst::OpenDoor),
                    KeyOutcome::CloseDoor => adjacent_door(&world, player.coord, DoorState::Open)
                        .map(ActionAst::CloseDoor),
                    KeyOutcome::Redraw | KeyOutcome::Nothing => None,
                };

            if let Some(act) = action {
                let events = world.step_player_action(act);
                let loc = world.locale;
                if let Some(last_msg) = events
                    .iter()
                    .filter_map(|e| match e {
                        GameEvent::LogMessage { text } => Some(text.clone()),
                        GameEvent::AttackLanded { damage, lethal, .. } => {
                            Some(Messages::tui_hit(*damage, *lethal, loc))
                        }
                        GameEvent::AttackMissed { .. } => Some(t("tui.miss", loc).into()),
                        GameEvent::DoorToggled { new_state, .. } => {
                            Some(Messages::door_state(&format!("{new_state:?}"), loc))
                        }
                        GameEvent::LevelChanged { to_depth, .. } => {
                            Some(Messages::level_enter(to_depth, loc))
                        }
                        _ => None,
                    })
                    .next_back()
                {
                    message = last_msg;
                }
            }
        }
    }

    Ok(())
}

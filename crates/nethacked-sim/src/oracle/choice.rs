//! The part of a trace before there is a world: C's `genl_player_setup`, played on a
//! [`CharacterChoice`] question by question, with C's draws and C's menus.

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};

use nethacked_core::Reply;
use nethacked_data::choice::CharacterPicks;
use nethacked_data::PetType;
use nethacked_types::Locale;

use super::{Draw, Tape, TapeMiss, Trace, TraceEvent};
use crate::CharacterChoice;

/// The events before `init_objects`, or none if nothing is asked there.
fn asked(trace: &Trace) -> &[TraceEvent] {
    let world = |e: &TraceEvent| matches!(e, TraceEvent::Step { .. });
    let Some(end) = trace.events.iter().position(world) else {
        return &[]; // its log starts in the game
    };
    let before = &trace.events[..end];
    match before.iter().any(|e| matches!(e, TraceEvent::Ask(_))) {
        true => before,
        false => &[],
    }
}

/// The answer that `cmd` types at the question that waits.
fn reply(choice: &CharacterChoice, cmd: &str) -> Result<Reply, String> {
    let (key, what) = cmd.split_once(' ').unwrap_or((cmd, ""));
    let rows = choice.keys_and_rows(Locale::En);
    let row_of = |found: &dyn Fn(&(char, String)) -> bool| {
        let at = rows.iter().position(found);
        at.map(|i| (i, 0)).ok_or(format!("{cmd}: no such row"))
    };
    match (key, what) {
        ("yn", "y") => Ok(Reply::Yes),
        ("yn", "n") => Ok(Reply::No),
        ("yn", "q") => Ok(Reply::Quit),
        ("yn", other) => Ok(Reply::Text(other.into())),
        ("pickrow", text) => Ok(Reply::Picks(vec![row_of(&|r| r.1.contains(text))?])),
        ("pick", keys) => {
            let picks = keys.chars().map(|k| row_of(&|r| r.0 == k));
            Ok(Reply::Picks(picks.collect::<Result<_, _>>()?))
        }
        _ => Err(format!("{cmd}: no answer")),
    }
}

/// Runs `f`; a draw that is not C's next one is the error.
fn play(choice: &mut CharacterChoice, f: impl FnOnce(&mut CharacterChoice)) -> Result<(), String> {
    catch_unwind(AssertUnwindSafe(|| f(choice))).map_err(|e| match e.downcast::<TapeMiss>() {
        Ok(miss) => format!("Rust drew {}, C {:?}", miss.rust, miss.c),
        Err(e) => std::panic::resume_unwind(e),
    })
}

/// Plays the choice of `trace`: every line of the menus, every question and every draw must be
/// C's. `None` if C asked nothing; else the character, with the number of answers.
///
/// # Errors
///
/// The first thing that is not C's.
pub fn replay_choice(trace: &Trace) -> Option<Result<(CharacterChoice, usize), String>> {
    let events = asked(trace);
    (!events.is_empty()).then(|| play_events(events))
}

/// The beginning of `role_init` of `trace`, for a game that `picks` leaves open: every draw must
/// be C's. The character it makes.
///
/// # Errors
///
/// The first draw that is not C's.
pub fn replay_role_init(trace: &Trace, picks: CharacterPicks) -> Result<CharacterChoice, String> {
    let of_choice = |d: &&Draw| {
        let sites = ["randrole_filtered ", "randrace ", "randgend ", "randalign "];
        sites.iter().any(|s| d.site.starts_with(s))
    };
    let draws = trace.events.iter().filter_map(|e| match e {
        TraceEvent::Rng(draw) => Some(draw),
        _ => None,
    });
    let mut choice = CharacterChoice::new(0, "wizard".into(), PetType::Any, picks);
    choice.tape = tape(draws.filter(of_choice).cloned().collect());
    play(&mut choice, CharacterChoice::role_init)?;
    match &choice.tape.draws {
        Some(left) if !left.is_empty() => Err(format!("C draws {left:?} too")),
        _ => Ok(choice),
    }
}

fn tape(draws: VecDeque<Draw>) -> Tape {
    Tape {
        draws: Some(draws),
        soft: true,
        ..Tape::default()
    }
}

fn play_events(events: &[TraceEvent]) -> Result<(CharacterChoice, usize), String> {
    let mut choice = CharacterChoice::new(0, "wizard".into(), PetType::Any, Default::default());
    let draws = events.iter().filter_map(|e| match e {
        TraceEvent::Rng(draw) => Some(draw.clone()),
        _ => None,
    });
    choice.tape = tape(draws.collect());
    play(&mut choice, |c| c.genl_player_setup(Locale::En))?;
    let (mut menu, mut answers) = (Vec::new(), 0);
    for event in events {
        match event {
            TraceEvent::Menu(line) => menu.push(line.clone()),
            TraceEvent::Ask(text) => {
                let view = choice
                    .pending_question()
                    .ok_or(format!("{text}: not asked"))?;
                let ours = (choice.menu_lines(Locale::En), view.text);
                let theirs = (std::mem::take(&mut menu), text.trim_end().to_string());
                if ours != theirs {
                    return Err(format!("answer {answers}: {ours:?} for {theirs:?}"));
                }
            }
            TraceEvent::Cmd(cmd) => {
                let reply = reply(&choice, cmd)?;
                play(&mut choice, |c| c.answer(&reply, Locale::En))?;
                answers += 1;
            }
            _ => {}
        }
    }
    // the driver's script was over: it selected nothing, and wrote no line of that
    if let (Some(TraceEvent::Ask(_)), true) = (events.last(), choice.question.is_some()) {
        play(&mut choice, |c| {
            c.answer(&Reply::Picks(Vec::new()), Locale::En)
        })?;
        answers += 1;
    }
    match (choice.pending_question(), &choice.tape.draws) {
        (Some(q), _) => Err(format!("{}: C does not ask it", q.text)),
        (_, Some(left)) if !left.is_empty() => Err(format!("C draws {left:?} too")),
        _ => Ok((choice, answers)),
    }
}

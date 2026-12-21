//! `replay_turns`: plays the hero's commands of a trace on a world made from
//! its first block, with C's draws of each command on a tape, and compares
//! the world, when `step_player_action` returns, with the lines C wrote
//! before the next `cmd` (README, *Monster state lines*).
//!
//! The replay stops at the first difference of any kind: it does not excuse one that follows a
//! function of another card (an X1 stub). It records the first stub the failing command entered
//! (`TurnDiff::stub`), so the difference names the card that owns it; `replay_calls` is the
//! replay that excuses a difference by the stub entered before it.

use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

use nethacked_core::{ActionAst, RunMode};
use nethacked_types::{Coord, Direction};

use super::calls::{DiffKind, Touched};
use super::compare::compare_state;
use super::loader::Loader;
use super::{Draw, Trace, TraceEvent};
use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// The first difference of a replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnDiff {
    /// The command, from 0: a group of keys (`m`, `s`) is one.
    pub command: usize,
    /// The game turn (`moves`) the command began in.
    pub turn: i64,
    /// The C `m_id` of the first monster that differs, if one does.
    pub monster: Option<u32>,
    pub kind: DiffKind,
    pub text: String,
    /// The first stub of another card the command entered before the difference (as
    /// `replay_calls` reads it with `take_entered_stubs_but_m5c`): the card that owns it owns
    /// the stop. `None`: no stub was entered, so the difference is the engine's own.
    pub stub: Option<&'static str>,
}

/// The result of [`replay_turns`].
#[derive(Debug, Clone, Default)]
pub struct TurnReport {
    /// The commands of the trace (debug commands included).
    pub commands: usize,
    /// The hero's commands played and compared.
    pub played: usize,
    /// Those that agreed in everything.
    pub agreed: usize,
    pub difference: Option<TurnDiff>,
    /// Why the replay stopped without a difference: a key the table has no
    /// action for.
    pub stopped: Option<String>,
    /// The fields of the trace the engine cannot hold.
    pub skipped: BTreeSet<String>,
}

impl TurnReport {
    /// The report as text.
    pub fn summary(&self) -> String {
        let mut s = format!(
            "{} commands, {} played, {} agreed\n",
            self.commands, self.played, self.agreed
        );
        if let Some(d) = &self.difference {
            s += &format!(
                "  first difference: command {} (turn {}) monster {:?} {:?}: {}\n",
                d.command, d.turn, d.monster, d.kind, d.text
            );
        }
        if let Some(why) = &self.stopped {
            s += &format!("  stopped: {why}\n");
        }
        s + &format!("  skipped fields: {:?}\n", self.skipped)
    }
}

/// The step of the hero's key in C's direction letters.
fn direction(key: &str) -> Option<(Direction, (i64, i64))> {
    Some(match key {
        "h" => (Direction::West, (-1, 0)),
        "j" => (Direction::South, (0, 1)),
        "k" => (Direction::North, (0, -1)),
        "l" => (Direction::East, (1, 0)),
        "y" => (Direction::NorthWest, (-1, -1)),
        "u" => (Direction::NorthEast, (1, -1)),
        "b" => (Direction::SouthWest, (-1, 1)),
        "n" => (Direction::SouthEast, (1, 1)),
        _ => return None,
    })
}

/// The prefix keys: `m` (move without fighting), `F` (fight), `G` and `g` (run and rush) and
/// the digits of a count.
fn is_prefix(key: &str) -> bool {
    ["m", "F", "G", "g"].contains(&key) || key.len() == 1 && key.as_bytes()[0].is_ascii_digit()
}

/// The commands of the driver, not of the hero: the world takes the lines.
fn is_setup(cmd: &str) -> bool {
    ["mkmon ", "monset ", "hungry "]
        .iter()
        .any(|p| cmd.starts_with(p))
}

fn is_answer(cmd: &str) -> bool {
    ["yn ", "pick ", "line ", "ext "]
        .iter()
        .any(|p| cmd.starts_with(p))
}

/// The recorded keys of one command as the engine's action; the count (digits) is returned too.
fn action_of(
    keys: &[&str],
    answers: &[&str],
    world: &SimulationWorld,
) -> Result<(ActionAst, u32), String> {
    let hero = world.hero_coord();
    let count: String = keys
        .iter()
        .take_while(|k| k.len() == 1 && k.as_bytes()[0].is_ascii_digit())
        .copied()
        .collect();
    let rest: Vec<&str> = keys
        .iter()
        .copied()
        .skip_while(|k| k.len() == 1 && k.as_bytes()[0].is_ascii_digit())
        .collect();
    let count = count.parse().unwrap_or(0);
    let (prefix, rest) = match rest.split_first() {
        Some((&p, r)) if ["F", "m", "G", "g"].contains(&p) => (p, r),
        _ => ("", &rest[..]),
    };
    let Some(&key) = rest.last() else {
        return Err("no key".into());
    };
    if let Some((dir, (dx, dy))) = direction(key) {
        let at = Coord::new_unchecked((hero.x as i64 + dx) as usize, (hero.y as i64 + dy) as usize);
        let action = match prefix {
            "F" => ActionAst::MeleeAttack(at),
            "G" => ActionAst::Run(dir, RunMode::Run),
            "g" => ActionAst::Run(dir, RunMode::Rush),
            _ => ActionAst::Move(dir),
        };
        return Ok((action, count));
    }
    // C `do_run_<dir>`: the shifted way
    if let Some((dir, _)) = direction(&key.to_lowercase()).filter(|_| key != key.to_lowercase()) {
        return Ok((ActionAst::Run(dir, RunMode::Shift), count));
    }
    let action = match key {
        "s" => ActionAst::Search,
        "." => ActionAst::Wait,
        ">" => ActionAst::Descend,
        "<" => ActionAst::Ascend,
        "," => ActionAst::PickUp,
        "E" | "w" | "t" | "a" | "q" => item_action(key, answers, world)?,
        other => return Err(format!("key {other:?} has no action in replay_turns")),
    };
    Ok((action, count))
}

/// The keys that pick the cursor's square (C `getpos`: `.`, `,`, `;`, `:`).
const PICK_KEYS: [&str; 4] = ["key .", "key ,", "key ;", "key :"];

/// A group of `_` (travel) whose cursor has not picked its square yet: the keys that move the
/// cursor are the command's.
fn travel_picking(group: &[String]) -> bool {
    group.first().is_some_and(|g| g == "key _")
        && !group[1..].iter().any(|g| PICK_KEYS.contains(&g.as_str()))
}

/// The action of a group of `_`: travel to the square C's cursor picked, the hero's `u.tx`,
/// `u.ty` after it (the cursor's keys are the frontend's).
fn travel_action(group: &[String], exp: &SimulationWorld) -> Option<ActionAst> {
    if group.first().is_none_or(|g| g != "key _") {
        return None;
    }
    let (tx, ty) = (exp.hero_rooms.tx, exp.hero_rooms.ty);
    Some(ActionAst::Travel(Coord::new_unchecked(
        tx.max(0) as usize,
        ty.max(0) as usize,
    )))
}

/// The action of a group of recorded lines: its keys and the answers C was given.
fn group_action(group: &[String], world: &SimulationWorld) -> Result<(ActionAst, u32), String> {
    let keys: Vec<&str> = (group.iter())
        .filter_map(|g| g.strip_prefix("key "))
        .collect();
    let answers: Vec<&str> = (group.iter())
        .filter(|g| is_answer(g))
        .map(String::as_str)
        .collect();
    action_of(&keys, &answers, world)
}

/// The item commands (`E`, `w`, `t`, `a`, `q`) with the answers C was given.
// C: engrave.c doengrave; wield.c dowield; dothrow.c dothrow; apply.c doapply; potion.c dodrink
fn item_action(key: &str, answers: &[&str], world: &SimulationWorld) -> Result<ActionAst, String> {
    let letter = |a: Option<&&str>| {
        a.and_then(|a| a.strip_prefix("yn "))
            .and_then(|l| l.chars().next())
    };
    let item = |l: Option<char>| {
        let l = l.ok_or("the item has no letter")?;
        (world.invent().iter())
            .position(|id| world.inv_letter(*id) == l)
            .ok_or(format!("no item {l:?}"))
    };
    Ok(match key {
        "w" if letter(answers.first()) == Some('-') => ActionAst::WieldHands,
        "w" => ActionAst::Wield(item(letter(answers.first()))?),
        "a" => ActionAst::Apply(item(letter(answers.first()))?),
        "q" => ActionAst::Quaff(item(letter(answers.first()))?),
        "t" => ActionAst::Throw {
            item: item(letter(answers.first()))?,
            count: None,
            shotlimit: None,
            dir: answers
                .get(1)
                .and_then(|a| a.strip_prefix("yn "))
                .and_then(direction)
                .map(|d| d.0),
        },
        "E" if letter(answers.first()) == Some('-') => {
            let text = (answers.iter())
                .find_map(|a| a.strip_prefix("line "))
                .ok_or("no text")?;
            ActionAst::Engrave {
                text: text.to_string(),
                medium: nethacked_core::EngravingMedium::Dust(1),
            }
        }
        other => {
            return Err(format!(
                "key {other:?} with these answers has no action in replay_turns"
            ))
        }
    })
}

struct Turns {
    exp: Loader,
    actual: Option<SimulationWorld>,
    group: Vec<String>,
    draws: Vec<Draw>,
    msgs: Vec<String>,
    touched: Touched,
    /// The game turn (`moves`) the group began in.
    start_turn: i64,
    report: TurnReport,
}

impl Turns {
    fn turn(&self) -> i64 {
        self.exp
            .hero
            .get("moves")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
    }

    /// The group is over: play it and compare.
    fn close(&mut self) -> bool {
        if self.group.is_empty() {
            return true;
        }
        let command = self.report.commands;
        self.report.commands += 1;
        let group = std::mem::take(&mut self.group);
        let turn = self.start_turn;
        let actual = self.actual.get_or_insert_with(|| self.exp.world.clone());
        if group.iter().any(|g| is_setup(g)) {
            // C's own lines make the world; its draws and messages are not a command's
            *actual = self.exp.world.clone();
            (self.draws, self.msgs) = (Vec::new(), Vec::new());
            self.touched = Touched::default();
            return true;
        }
        let travel = travel_action(&group, &self.exp.world).map(|a| (a, 0));
        let travels = travel.is_some();
        let (action, count) = match travel.map_or_else(|| group_action(&group, actual), Ok) {
            Ok(a) => a,
            Err(e) => {
                self.report.stopped = Some(format!("command {command}: {e}"));
                return false;
            }
        };
        self.report.played += 1;
        // C's `m` prefix forces a search or a rest (iflags.menu_requested)
        let forced = !travels && group.iter().any(|g| g == "key m");
        let (draws, msgs) = (
            std::mem::take(&mut self.draws),
            std::mem::take(&mut self.msgs),
        );
        let found = play(
            actual,
            action,
            (count, forced),
            draws,
            &msgs,
            &self.exp,
            &self.touched,
        );
        self.touched = Touched::default();
        match found {
            None => self.report.agreed += 1,
            Some((monster, kind, text, stub)) => {
                self.report.difference = Some(TurnDiff {
                    command,
                    turn,
                    monster,
                    kind,
                    text,
                    stub,
                });
                return false;
            }
        }
        true
    }
}

type Found = Option<(Option<u32>, DiffKind, String, Option<&'static str>)>;

/// The hero's command, after C's `m` prefix when `forced`. C reads no
/// command while the hero is helpless (allmain.c:379-387, 532-536): the turns
/// she cannot act are the command's she lost them in.
fn step(actual: &mut SimulationWorld, action: ActionAst, forced: bool) -> Vec<GameEvent> {
    let mut events = if forced {
        actual.step_menu_requested(action)
    } else {
        actual.step_player_action(action)
    };
    while actual.hero_helpless() && actual.hero_in_play() {
        events.extend(actual.step_player_action(ActionAst::Wait));
    }
    events
}

/// Plays one action on `actual` (after C's `m` prefix when `forced`) and
/// compares it with the expected world.
fn play(
    actual: &mut SimulationWorld,
    action: ActionAst,
    (count, forced): (u32, bool),
    draws: Vec<Draw>,
    msgs: &[String],
    exp: &Loader,
    touched: &Touched,
) -> Found {
    actual.attach_soft_tape(draws);
    actual.take_entered_stubs();
    let m5c = actual.m5c_level();
    actual.moveloop.multi = count;
    let run = catch_unwind(AssertUnwindSafe(|| step(actual, action, forced)));
    let stub = |w: &mut SimulationWorld| w.take_entered_stubs_but_m5c(m5c).first().map(|s| s.0);
    let events = match run {
        Ok(e) => e,
        Err(p) => {
            let d = super::compare::unwound(p);
            return Some((None, d.kind, d.text, stub(actual)));
        }
    };
    let stub = stub(actual);
    if actual.tape_left() > 0 {
        return Some((
            None,
            DiffKind::Draw,
            format!("C made {} draws Rust did not", actual.tape_left()),
            stub,
        ));
    }
    let rust: Vec<&str> = (events.iter())
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    if rust != msgs.iter().map(String::as_str).collect::<Vec<_>>() {
        return Some((
            None,
            DiffKind::Message,
            format!("C {msgs:?}, Rust {rust:?}"),
            stub,
        ));
    }
    let diffs = compare_state(actual, exp, touched);
    diffs.into_iter().next().map(|d| {
        let id = d
            .text
            .strip_prefix("mon ")
            .and_then(|t| t.split(' ').next());
        (id.and_then(|i| i.parse().ok()), d.kind, d.text, stub)
    })
}

/// Plays the hero's commands of the trace and compares the world after each
/// with the lines C wrote before the next `cmd`. It stops at the first
/// difference, which it reports with its command, turn and monster.
///
/// The world follows C's lines for the driver's own commands (`mkmon`,
/// `monset`, `hungry`). The table of keys has the moves, `F`, `m`, `G` and `g` with a
/// direction, the shifted directions, `_` with its cursor's keys, `s`, `.`, `<`, `>` and `,`;
/// another key stops the replay (`stopped`).
///
/// # Panics
///
/// Never for a panic of the engine: that is a difference. It panics if a state
/// line of the trace does not parse.
pub fn replay_turns(t: &Trace) -> TurnReport {
    let mut s = Turns {
        exp: Loader::new(t),
        actual: None,
        group: Vec::new(),
        draws: Vec::new(),
        msgs: Vec::new(),
        touched: Touched::default(),
        start_turn: 0,
        report: TurnReport::default(),
    };
    for e in &t.events {
        if let TraceEvent::Cmd(c) = e {
            let last_is_prefix = s
                .group
                .last()
                .is_some_and(|g| g.strip_prefix("key ").is_some_and(is_prefix));
            let picking = travel_picking(&s.group);
            if !is_answer(c) && !last_is_prefix && !picking && !s.close() {
                break;
            }
            if s.group.is_empty() {
                // the lines of the block so far are the world before the
                // command: its new monsters are on the map now (T2)
                s.exp.end_group();
                s.actual.get_or_insert_with(|| s.exp.world.clone());
                s.start_turn = s.turn();
                s.touched = Touched::default();
            }
            s.group.push(c.clone());
            continue;
        }
        match s.exp.apply_event(e) {
            Some(line) => s.touched.note(&line),
            None => match e {
                TraceEvent::Rng(d) if !s.group.is_empty() => s.draws.push(d.clone()),
                // the cursor's own lines after travel's prompt are the frontend's
                TraceEvent::Msg(_) if travel_picking(&s.group) && !s.msgs.is_empty() => {}
                TraceEvent::Msg(m) if !s.group.is_empty() => s.msgs.push(m.clone()),
                _ => {}
            },
        }
    }
    if s.report.difference.is_none() && s.report.stopped.is_none() {
        s.close();
    }
    s.report.skipped = s.exp.skipped.clone();
    s.report
}

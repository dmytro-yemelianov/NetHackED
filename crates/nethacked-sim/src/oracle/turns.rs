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

use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::ActionAst;
use nethacked_i18n::{Locale, Messages};
use nethacked_types::DoorState;

use super::calls::{DiffKind, Touched};
use super::compare::compare_state;
use super::loader::Loader;
use super::{Draw, Trace, TraceEvent};
use crate::events::GameEvent;
use crate::polyself::POLY_CONTROLLED;
use crate::world::SimulationWorld;

mod keys;
mod magic_keys;
mod replies;
mod setup;
use keys::{
    answers_after, asked_replies, cursor_moved, cursor_reply, group_action, is_answer, is_prefix,
    is_setup, picked, travel_action, travel_picking, Command,
};
use replies::without_debug;
use setup::{ends_at_die, looked, set_up, told_of_her_load};

/// The lines after which C reads the cursor's keys.
const ASKS_A_PLACE: [fn(Locale) -> &'static str; 4] = [
    Messages::cast_where,
    Messages::jump_where,
    Messages::explosion_where,
    Messages::where_to_hit,
];

/// Whether `m` asks a teleport's square, of the hero or of her and her steed.
fn asks_where_to(m: &str) -> bool {
    let steed = m.strip_prefix("Where do you and ");
    let steed = steed.and_then(|m| m.strip_suffix(" want to be teleported?"));
    m == Messages::where_teleported(steed, Locale::En)
}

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
    /// `replay_calls` reads it with `take_entered_stubs_at`): the card that owns it owns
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
    /// The command, from 0, in which C's debug hero outlived her death: the
    /// trace has commands after it, which are not played.
    pub outlived: Option<usize>,
    /// The C function of the command it stopped at, when the engine does not
    /// have it yet (`magic_keys`).
    pub not_ported: Option<&'static str>,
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

struct Turns {
    exp: Loader,
    actual: Option<SimulationWorld>,
    group: Vec<String>,
    draws: Vec<Draw>,
    msgs: Vec<String>,
    touched: Touched,
    /// Where in the group the cursor's keys begin, after C asked where to teleport.
    cursor: Option<usize>,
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

    /// C's cursor asks where to teleport and has not picked its square yet.
    fn cursor_moves(&self) -> bool {
        self.cursor.is_some_and(|from| !picked(&self.group[from..]))
    }

    /// What the cursor's `keys` say: the square they pick from where she is,
    /// or, for a teleport, the one she lands on.
    fn cursor_answer(&self, keys: &[String]) -> Option<String> {
        let start = { self.actual.as_ref() }.map(|w| magic_keys::cursor_start(w, &self.msgs));
        match start.filter(|_| !self.msgs.iter().any(|m| asks_where_to(m))) {
            Some(start) => cursor_moved(start, keys),
            None => Some(cursor_reply(&self.exp.world)),
        }
    }

    /// Notes a line of the trace, but for those of a cursor, which are the
    /// frontend's.
    fn note_line(&mut self, m: &str) {
        // C: end.c done, whose "Die?" only debug mode asks
        if self.touched.outlived || m == "OK, so you don't die." {
            self.touched.outlived = true;
            return;
        }
        let travel = travel_picking(&self.group) && !self.msgs.is_empty();
        if travel || self.cursor_moves() || m.starts_with("(For instructions type a '") {
            return;
        }
        let browses = magic_keys::browses(m);
        if self.group.is_empty() && !browses {
            return;
        }
        if browses || asks_where_to(m) || ASKS_A_PLACE.iter().any(|asks| m == asks(Locale::En)) {
            self.cursor = Some(self.group.len());
        }
        if !browses {
            self.msgs.push(m.to_string());
        }
    }

    /// [`Self::close`] with a command of the trace still to come: a replay
    /// that stops with nothing against it stopped at a death she outlived.
    fn close_before_more(&mut self) -> bool {
        let goes_on = self.close();
        let r = &mut self.report;
        if !goes_on && r.difference.is_none() && r.stopped.is_none() {
            r.outlived = Some(r.commands - 1);
        }
        goes_on
    }

    /// The group is over: play it and compare.
    fn close(&mut self) -> bool {
        if self.group.is_empty() {
            return true;
        }
        let (command, turn) = (self.report.commands, self.start_turn);
        self.report.commands += 1;
        let mut group = std::mem::take(&mut self.group);
        let mut replies = asked_replies(&group);
        if let Some(from) = self.cursor.take() {
            let keys = group.split_off(from);
            replies.extend(self.cursor_answer(&keys));
            replies.extend(answers_after(keys));
        }
        let actual = self.actual.get_or_insert_with(|| looked(&self.exp.world));
        let (draws, msgs) = (
            std::mem::take(&mut self.draws),
            std::mem::take(&mut self.msgs),
        );
        if group.iter().any(|g| is_setup(g)) {
            // C's own lines make the world; its draws and messages are not a command's
            self.exp.end_group();
            (*actual, self.touched) = (set_up(&self.exp.world, &group, draws), Touched::default());
            return true;
        }
        let travel = travel_action(&group, &self.exp.world).map(|a| (Command::Act(a), 0));
        let travels = travel.is_some();
        let found = travel.map_or_else(|| group_action(&group, actual), Ok);
        let Some((action, count)) = playable(&mut self.report, command, found) else {
            return false;
        };
        drop_object_answer(&action, &mut replies);
        self.report.played += 1;
        self.exp.end_group(); // the monsters of a new level

        // C's `m` prefix forces a search or a rest (iflags.menu_requested)
        let forced = !travels && group.iter().any(|g| g == "key m");
        let found = play(
            actual,
            (action, &replies),
            (count, forced),
            draws,
            &msgs,
            &self.exp,
            &self.touched,
        );
        let outlived = std::mem::take(&mut self.touched).outlived;
        let Some((monster, kind, text, stub)) = found else {
            self.report.agreed += 1;
            return !outlived;
        };
        self.report.difference = Some(TurnDiff {
            command,
            turn,
            monster,
            kind,
            text,
            stub,
        });
        false
    }
}

/// The first answer of `e` named the object, unless she was asked about the floor.
fn drop_object_answer(action: &Command, replies: &mut Vec<String>) {
    if matches!(action, Command::Act(ActionAst::Eat(_))) && !replies.is_empty() {
        replies.remove(0);
    }
}

/// The command to play, or why the replay stops at it: a key with no action,
/// or a command the engine does not have.
fn playable(
    report: &mut TurnReport,
    command: usize,
    found: Result<(Command, u32), String>,
) -> Option<(Command, u32)> {
    let why = match found {
        Ok((Command::NotPorted(function, card), _)) => {
            report.not_ported = Some(function);
            format!("{function} is not ported ({card})")
        }
        Ok(a) => return Some(a),
        Err(e) => e,
    };
    report.stopped = Some(format!("command {command}: {why}"));
    None
}

type Found = Option<(Option<u32>, DiffKind, String, Option<&'static str>)>;

/// The hero's command, after C's `m` prefix when `forced`. C reads no
/// command while the hero is helpless (allmain.c:379-387, 532-536): the turns
/// she cannot act are the command's she lost them in.
/// The questions of a shop, a priest and a guard take `replies`, as C was answered.
fn step(
    actual: &mut SimulationWorld,
    command: Command,
    replies: &[String],
    forced: bool,
) -> Vec<GameEvent> {
    let mut events = Vec::new();
    setup::energy_without_speed(actual);
    let debug_polyself = matches!(command, Command::Polyself);
    let action = match command {
        Command::Act(action) => Some(action),
        // C: wizcmds.c wiz_polyself
        Command::Polyself => {
            let mut speed = actual.scheduler.hero_speed;
            actual.polyself(POLY_CONTROLLED, &mut events);
            actual.prorate_movement(&mut speed);
            None
        }
        Command::Look => {
            actual.look_here(0, false, &mut events); // C: invent.c dolook
            return events;
        }
        Command::Inventory => return events, // its window is the frontend's
        Command::WizDetect => {
            actual.findit(&mut events);
            return events;
        }
        Command::WizWish => {
            actual.wiz_wish(forced);
            None
        }
        Command::ToAstral => return magic_keys::to_astral(actual),
        Command::WizCast(otyp) => {
            let start = actual.begin_hero_action();
            if actual.dowizcast(otyp, &mut events) {
                actual.scheduler.hero_act(NORMAL_SPEED);
            }
            actual.end_hero_action(start, false, &mut events);
            None
        }
        Command::NotPorted(..) => unreachable!("the replay stops before it"),
    };
    events.extend(match action {
        Some(action) if forced => actual.step_menu_requested(action),
        Some(action) => actual.step_player_action(action),
        None => Vec::new(),
    });
    let mut replies = replies.iter();
    while let Some(reply) = replies::shop_reply(actual, &mut replies) {
        events.extend(actual.step_player_action(ActionAst::Answer(reply)));
    }
    if debug_polyself {
        // it took no time, and the loop comes round to the next key
        actual.m_everyturn_effect(actual.player_id, &mut events); // C: allmain.c:481
    }
    while actual.hero_helpless() && actual.hero_in_play() {
        events.extend(actual.step_player_action(ActionAst::Wait));
    }
    events
}

/// Plays one action on `actual` (after C's `m` prefix when `forced`) and
/// compares it with the expected world.
fn play(
    actual: &mut SimulationWorld,
    (action, replies): (Command, &[String]),
    (count, forced): (u32, bool),
    draws: Vec<Draw>,
    msgs: &[String],
    exp: &Loader,
    touched: &Touched,
) -> Found {
    actual.attach_soft_tape(draws);
    actual.take_entered_stubs();
    actual.moveloop.multi = count;
    let run = catch_unwind(AssertUnwindSafe(|| step(actual, action, replies, forced)));
    let stub = |w: &mut SimulationWorld| w.take_entered_stubs().first().copied();
    let events = match run {
        Ok(e) => e,
        Err(p) => {
            let d = super::compare::unwound(p);
            // C's draws after its `Die?` were dropped, the engine's stay
            let over = d.text.ends_with("C: no draw left") && actual.game_end().is_some();
            return (!over || !touched.outlived).then(|| (None, d.kind, d.text, stub(actual)));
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
    let loc = actual.locale;
    // the trace's lines have no space at their end
    let lines = events.iter().filter_map(|e| line_of(e, loc));
    let mut rust: Vec<&str> = lines.map(str::trim_end).collect();
    let dead = actual.game_end().is_some();
    if dead && touched.outlived {
        rust.truncate(msgs.len()); // C's `really_done` did not run
    }
    if rust != msgs.iter().map(|m| without_debug(m)).collect::<Vec<_>>() {
        return Some((
            None,
            DiffKind::Message,
            format!("C {msgs:?}, Rust {rust:?}"),
            stub,
        ));
    }
    if touched.outlived && !dead {
        let text = "C's hero dies in this command (Die?), Rust's lives on";
        return Some((None, DiffKind::Hero, text.into(), stub));
    }
    if dead && (touched.outlived || !touched.hero) {
        return None; // C's `done` writes no state of a game that is over
    }
    let first = compare_state(actual, exp, touched).into_iter().next();
    first.map(|d| (monster_of(&d.text), d.kind, d.text, stub))
}

/// The id of the monster a difference is about.
fn monster_of(text: &str) -> Option<u32> {
    text.strip_prefix("mon ")?.split(' ').next()?.parse().ok()
}

/// Plays the hero's commands of the trace and compares the world after each
/// with the lines C wrote before the next `cmd`. It stops at the first
/// difference, which it reports with its command, turn and monster.
///
/// The world follows C's lines for the driver's own commands (`mkmon`,
/// `monset`, `hungry`). The table of keys has the moves, `F`, `m`, `G` and `g` with a
/// direction, the shifted directions, `_` with its cursor's keys, `s`, `.`, `<`, `>`, `,`,
/// `:`, `i`, `^V` to the Astral Plane, `#` with `chat`, `force` and `untrap`, `o`, `c`, `p`, `D` with the coins alone, the item commands of
/// `item_action` and the commands of magic (`magic_keys`); another key stops the replay (`stopped`).
///
/// # Panics
///
/// Never for a panic of the engine: that is a difference. It panics if a state
/// line of the trace does not parse.
pub fn replay_turns(t: &Trace) -> TurnReport {
    replay_turns_from(t, |_| {})
}

/// [`replay_turns`] of a world that `prepare` completes before the first
/// command, with what the trace's scenario made and no line of it tells: the
/// buried objects of the level.
pub fn replay_turns_from(t: &Trace, prepare: impl Fn(&mut SimulationWorld)) -> TurnReport {
    let mut s = Turns {
        exp: Loader::new(t),
        actual: None,
        group: Vec::new(),
        draws: Vec::new(),
        msgs: Vec::new(),
        touched: Touched::default(),
        cursor: None,
        start_turn: 0,
        report: TurnReport::default(),
    };
    for e in &t.events {
        if let TraceEvent::Cmd(c) = e {
            let last_key = s.group.last().and_then(|g| g.strip_prefix("key "));
            let last_is_prefix = last_key.is_some_and(is_prefix);
            let picking = travel_picking(&s.group) || s.cursor_moves();
            if !is_answer(c) && !last_is_prefix && !picking && !s.close_before_more() {
                break;
            }
            if s.group.is_empty() {
                // the lines of the block so far are the world before the
                // command: its new monsters are on the map now (T2)
                s.exp.end_group();
                if s.actual.is_none() {
                    // the trace does not name `u.urooms`: they are those of her square
                    s.exp.world.hero_stands_in_rooms();
                    told_of_her_load(&mut s.exp.world);
                    prepare(s.actual.insert(s.exp.world.clone()));
                    s.actual = s.actual.as_ref().map(looked);
                }
                s.start_turn = s.turn();
                s.touched = Touched::default();
            }
            s.group.push(c.clone());
            continue;
        }
        match s.exp.apply_event(e) {
            Some(line) => s.touched.note(&line),
            None => match e {
                TraceEvent::Rng(d) if !s.group.is_empty() && !s.touched.outlived => {
                    s.draws.push(d.clone())
                }
                // the window of `#genocided`, which the engine says line by line
                TraceEvent::Win(m) if s.group.iter().any(|g| g == "ext genocided") => {
                    s.msgs.push(m.trim_end().to_string());
                }
                TraceEvent::Msg(m) => s.note_line(m),
                _ => {}
            },
        }
    }
    if s.report.difference.is_none() && s.report.stopped.is_none() {
        s.touched.outlived |= ends_at_die(t);
        s.close();
    }
    s.report.skipped = s.exp.skipped.clone();
    s.report
}

/// The line of the screen an event is: the frontends word a door's own event.
fn line_of(event: &GameEvent, locale: Locale) -> Option<&str> {
    match event {
        GameEvent::LogMessage { text } => Some(text),
        GameEvent::DoorToggled { new_state, .. } => match new_state {
            DoorState::Open => Some(Messages::door_opens(locale)),
            DoorState::Closed => Some(Messages::door_closes(locale)),
            _ => None,
        },
        _ => None,
    }
}

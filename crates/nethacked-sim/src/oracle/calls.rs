//! `replay_calls`: every recorded call of one C function, run by the Rust
//! function of the caller's choosing on a clone of the world as it was before
//! the call, and compared with C's return value, draws, messages and changed
//! lines (README, *Calls*).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use nethacked_arena::ActorId;
use nethacked_types::Coord;

use super::compare::finish_call;
use super::loader::{mon_by_id, Loader};
use super::state::{Fields, StateLine};
use super::{Draw, Trace, TraceEvent};
use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// What a Rust function returns, in the terms of C's `ret` line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallRet {
    /// A void function (`-`).
    Void,
    /// A number: a bool is 0 or 1, a `MMOVE_*` its value.
    Int(i64),
    /// A monster, `None` for 0.
    Mon(Option<ActorId>),
}

/// What a call gives back: the return value, the squares of `mfndpos` (the
/// `poss` lines: x, y, `info`) and the events, from which the messages are read.
#[derive(Debug, Clone)]
pub struct CallOutcome {
    pub ret: CallRet,
    pub poss: Option<Vec<(i64, i64, i64)>>,
    pub events: Vec<GameEvent>,
    /// The result fields of the `ret` line the function computes
    /// (`hitflags`, `ootmp`, `defensive`, `offensive`, `misc`, `has_defense`),
    /// compared with C's. Empty: the ret's fields are not compared and the
    /// report's `skipped` names them as `ret.<field>`.
    pub results: BTreeMap<String, i64>,
    /// Differences the caller found itself (`replay_mhitm`: `mhitm_data`).
    pub extra: Vec<Diff>,
}

impl CallOutcome {
    pub fn new(ret: CallRet, events: Vec<GameEvent>) -> Self {
        Self {
            ret,
            poss: None,
            events,
            results: BTreeMap::new(),
            extra: Vec::new(),
        }
    }
}

/// The parsed arguments of a `call <function> <m_id or -> name=value...` line.
#[derive(Debug, Clone)]
pub struct CallArgs {
    pub function: String,
    /// The monster the function works on, as an actor of the world.
    pub mon: Option<ActorId>,
    /// Its `m_id`, `None` for `-`.
    pub m_id: Option<u32>,
    /// The whole `ret` line of the call: its first word is the result, the
    /// rest are the fields the kit adds (`hitflags=`, `ootmp=`, ...).
    pub ret: StateLine,
    /// `name=value` arguments (a species is its number or the text `-`).
    pub fields: Fields,
}

impl CallArgs {
    /// The number `name`, 0 if the call has none.
    pub fn int(&self, name: &str) -> i64 {
        self.fields.get(name).and_then(|v| v.as_i64()).unwrap_or(0)
    }

    /// The number `name` of the `ret` line, `None` if it has none.
    pub fn ret_int(&self, name: &str) -> Option<i64> {
        self.ret.fields.get(name).and_then(|v| v.as_i64())
    }

    /// The actor an argument names: C's `m_id`, where 0 is the hero
    /// (`ORC_WHO`, `&gy.youmonst`), as `magr=` and `mdef=` and `who=` write it.
    pub fn actor(&self, w: &SimulationWorld, name: &str) -> Option<ActorId> {
        let n = self.fields.get(name)?.as_u64()? as u32;
        if n == 0 {
            Some(w.player_id)
        } else {
            mon_by_id(w, n)
        }
    }

    /// A boolean argument.
    pub fn flag(&self, name: &str) -> bool {
        self.int(name) != 0
    }

    /// The square `x`, `y`.
    pub fn at(&self) -> Coord {
        Coord::new_unchecked(self.int("x") as usize, self.int("y") as usize)
    }

    /// The species argument `name` as an index into the ruleset's monsters,
    /// `None` for `-` (a null pointer).
    pub fn mndx(&self, w: &SimulationWorld, name: &str) -> Option<usize> {
        let n = self.fields.get(name)?.as_i64()?;
        w.ruleset
            .monsters
            .iter()
            .position(|d| d.id.is_some_and(|i| i.0 as i64 == n))
    }
}

/// What differed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiffKind {
    Return,
    Draw,
    Message,
    Poss,
    Mon,
    Square,
    Object,
    Hero,
    Vitals,
    Panic,
}

/// One difference of one call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diff {
    pub kind: DiffKind,
    pub text: String,
}

/// A call that did not agree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallDiff {
    /// The number of the call among those of the function, from 0.
    pub call: usize,
    /// The index of its `call` line among the trace's events.
    pub event: usize,
    /// The stubs it entered, in order.
    pub entered: Vec<String>,
    /// The draws that agreed before the first that did not.
    pub draws_agreed: usize,
    pub diffs: Vec<Diff>,
}

/// The result of [`replay_calls`].
#[derive(Debug, Clone, Default)]
pub struct CallReport {
    pub function: String,
    /// The calls of the function in the trace (the ones inside another call of it are not counted).
    pub calls: usize,
    /// The calls that agreed in everything.
    pub agreed: usize,
    /// The calls that differed, with no stub to account for it.
    pub differed: Vec<CallDiff>,
    /// The calls whose first difference a stub accounts for, by its name: a
    /// draw that went wrong right after the stub (no draw agreed between),
    /// or a return, message or state with every draw agreed (GR10-8).
    pub entered: BTreeMap<String, Vec<CallDiff>>,
    /// The fields of the trace the engine cannot hold, `tag.field`.
    pub skipped: BTreeSet<String>,
}

impl CallReport {
    /// The calls that entered a stub (a call that entered two is counted once).
    pub fn entered_calls(&self) -> usize {
        let all: BTreeSet<usize> = self.entered.values().flatten().map(|d| d.call).collect();
        all.len()
    }

    /// The first call that differed, with or without a stub.
    pub fn first_difference(&self) -> Option<&CallDiff> {
        let mut all = self.differed.iter().chain(self.entered.values().flatten());
        all.next()
            .map(|first| all.fold(first, |a, d| if d.call < a.call { d } else { a }))
    }

    /// The report as text: the counts, the first difference, the skipped fields.
    pub fn summary(&self) -> String {
        let mut s = format!(
            "{}: {} calls, {} agreed, {} differed, {} entered a stub\n",
            self.function,
            self.calls,
            self.agreed,
            self.differed.len(),
            self.entered_calls()
        );
        for (name, ds) in &self.entered {
            let agreed: Vec<usize> = ds.iter().map(|d| d.draws_agreed).collect();
            let _ = writeln!(
                s,
                "  stub {name}: {} calls, draws agreed before: {agreed:?}",
                ds.len()
            );
        }
        if let Some(d) = self.first_difference() {
            let _ = writeln!(
                s,
                "  first: call {} (event {}), {} draws agreed",
                d.call, d.event, d.draws_agreed
            );
            for x in &d.diffs {
                let _ = writeln!(s, "    {:?}: {}", x.kind, x.text);
            }
        }
        let _ = writeln!(s, "  skipped fields: {:?}", self.skipped);
        s
    }
}

/// What the state lines of a span name.
#[derive(Debug, Clone, Default)]
pub(super) struct Touched {
    pub(super) mons: BTreeSet<u32>,
    pub(super) sqs: BTreeSet<(usize, usize)>,
    pub(super) hero: bool,
    pub(super) vitals: BTreeSet<i64>,
    /// She died and C's debug mode let her live on, which the engine has not: the scene is
    /// over there.
    pub(super) outlived: bool,
}

impl Touched {
    /// Notes what a state line changed.
    pub(super) fn note(&mut self, line: &StateLine) {
        let n = |i| line.word_int(i).unwrap_or(0);
        match line.tag.as_str() {
            "mon" | "mongone" => drop(self.mons.insert(n(0) as u32)),
            "sq" => drop(self.sqs.insert((n(0) as usize, n(1) as usize))),
            "hero" => self.hero = true,
            "vitals" => drop(self.vitals.insert(n(0))),
            _ => {}
        }
    }
}

/// An open call of the function being replayed.
pub(super) struct Capture {
    pub(super) line: StateLine,
    pub(super) event: usize,
    pub(super) depth: usize,
    pub(super) before: SimulationWorld,
    pub(super) draws: Vec<Draw>,
    pub(super) msgs: Vec<String>,
    pub(super) poss: Vec<(i64, i64, i64)>,
    pub(super) touched: Touched,
    pub(super) ret: StateLine,
}

impl Capture {
    fn new(line: StateLine, event: usize, depth: usize, before: SimulationWorld) -> Self {
        Self {
            line,
            event,
            depth,
            before,
            draws: Vec::new(),
            msgs: Vec::new(),
            poss: Vec::new(),
            touched: Touched::default(),
            ret: StateLine::default(),
        }
    }

    /// Notes what a state line inside the call changed.
    fn touch(&mut self, line: &StateLine) {
        self.touched.note(line);
        if line.tag == "poss" {
            let at = line.words.first().and_then(|w| w.split_once(','));
            let (x, y) = at.map_or((0, 0), |(x, y)| {
                (x.parse().unwrap_or(0), y.parse().unwrap_or(0))
            });
            self.poss.push((x, y, line.int("info")));
        }
    }

    pub(super) fn args(&self, w: &SimulationWorld) -> CallArgs {
        let m_id = self.line.word_int(1).ok().map(|n| n as u32);
        CallArgs {
            function: self.line.words[0].clone(),
            mon: m_id.and_then(|m| mon_by_id(w, m)),
            m_id,
            ret: self.ret.clone(),
            fields: self.line.fields.clone(),
        }
    }
}

/// Runs `f` for every call of `function` in the trace.
///
/// `f` gets a clone of the world as it was before the call, with the call's
/// draws on a tape, and the parsed arguments. A call that is inside another
/// call of the same function belongs to the outer one. The report counts the
/// calls that agreed, that differed, and that entered a stub, and gives the
/// number of draws that agreed before the first that did not.
///
/// # Panics
///
/// Panics if a state line does not parse or has a field the loader does not know.
pub fn replay_calls<F>(t: &Trace, function: &str, mut f: F) -> CallReport
where
    F: FnMut(&mut SimulationWorld, &CallArgs) -> CallOutcome,
{
    let mut l = Loader::new(t);
    let mut report = CallReport {
        function: function.to_string(),
        ..Default::default()
    };
    let mut stack: Vec<String> = Vec::new();
    let mut cap: Option<Capture> = None;
    for (i, e) in t.events.iter().enumerate() {
        let line = l.apply_event(e);
        if line.is_none() {
            on_event(&mut cap, e);
            continue;
        }
        let line = line.expect("a state line");
        match line.tag.as_str() {
            "call" => {
                l.end_group();
                let name = line.words.first().cloned().unwrap_or_default();
                if cap.is_none() && name == function {
                    cap = Some(Capture::new(line, i, stack.len(), l.world.clone()));
                }
                stack.push(name);
            }
            "ret" => {
                stack.pop();
                if cap.as_ref().is_some_and(|c| c.depth == stack.len()) {
                    let mut c = cap.take().expect("capture");
                    let ret = line.words.get(1).cloned();
                    c.ret = line;
                    finish_call(&mut report, &mut f, &l, c, ret);
                }
            }
            _ => cap.iter_mut().for_each(|c| c.touch(&line)),
        }
    }
    report.skipped.extend(l.skipped);
    report
}

fn on_event(cap: &mut Option<Capture>, e: &TraceEvent) {
    let Some(c) = cap else { return };
    match e {
        TraceEvent::Rng(d) => c.draws.push(d.clone()),
        TraceEvent::Msg(m) => c.msgs.push(m.clone()),
        _ => {}
    }
}

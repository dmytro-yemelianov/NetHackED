//! The replay of one level: C's draws are made from the raw numbers of C's generator, the
//! engine's steps run, the draws and then the level are compared.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};

use super::super::TapeMiss;
use super::compare::level_diffs;
use super::draws::compare_draws;
use super::gen::{Drawn, RawGen};
use super::steps;
use super::trace::{LevelTrace, Made, Mark, Seg};
use super::world::place_of;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// What part of the making of a level a replay runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelMode {
    /// `load_special` (or `makemaz`'s maze without a file), from the `enter` mark to `leave`.
    Load,
    /// The engine's steps from `makemaz` (or the Rogue level's rooms) to the end of
    /// `level_finalize_topology`, against the whole trace.
    Steps,
    /// The world's own `mklev`, against the whole trace.
    Mklev,
}

/// How far a replay that did not fail got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    /// Every draw and the whole level agree.
    Whole,
    /// `draws` of C's draws agreed; a stub of another card was entered at the first
    /// difference.
    UpTo { stub: &'static str, draws: usize },
}

#[derive(Debug, Clone, Default)]
pub struct LevelReport {
    /// C's draws that agreed before the first that did not.
    pub compared: usize,
    /// C's draws of the part replayed.
    pub c_draws: usize,
    /// C's draws before the part under test (`getbones`' of a whole level): a stub reached
    /// with no more than these agreed has compared nothing.
    pub lead: usize,
    /// The first draw that parts, with C's function and line.
    pub parted: Option<String>,
    /// The C draws a hashed run covers from `compared` on: a stub entered in it excuses.
    pub span: usize,
    /// The stubs entered, each with the draws made before it.
    pub stubs: Vec<(&'static str, usize)>,
    /// What differs in the level (or the dungeon).
    pub diffs: Vec<String>,
    /// Fields of the trace that the engine cannot hold.
    pub skipped: BTreeSet<String>,
    pub panic: Option<String>,
}

impl LevelReport {
    pub(super) fn new(c_draws: usize) -> Self {
        LevelReport {
            c_draws,
            ..LevelReport::default()
        }
    }

    /// The stub that was entered where the draws part. With every draw agreed nothing
    /// parted, so no stub excuses: one that draws nothing would hide any difference.
    fn excuse(&self) -> Option<&'static str> {
        self.parted.as_ref()?;
        let near = |at: usize| at >= self.compared && at <= self.compared + self.span;
        self.stubs.iter().find(|s| near(s.1)).map(|s| s.0)
    }

    /// Whether the replay agrees, or how far it agrees before another card's stub.
    ///
    /// # Errors
    ///
    /// The difference: a draw, the level (with every draw agreed, also beside a stub), a
    /// panic, or a stub reached before any draw was compared.
    pub fn verdict(&self) -> Result<Reach, String> {
        let shown = || {
            let diffs: Vec<&String> = self.diffs.iter().take(12).collect();
            let stubs: Vec<&str> = self.stubs.iter().take(6).map(|s| s.0).collect();
            format!(
                "{} of {} draws agreed; stubs {stubs:?}; {}{} level differences {diffs:#?}",
                self.compared,
                self.c_draws,
                self.parted.clone().map_or(String::new(), |p| p + "; "),
                self.diffs.len()
            )
        };
        if let Some(p) = &self.panic {
            return Err(format!("panic: {p}; {}", shown()));
        }
        let reached = self.stubs.first().filter(|_| self.compared <= self.lead);
        if let Some(&(stub, _)) = reached.filter(|_| self.c_draws > 0) {
            return Err(format!(
                "reached the stub {stub} before any draw was compared"
            ));
        }
        if self.parted.is_none() && self.diffs.is_empty() {
            return Ok(Reach::Whole);
        }
        match self.excuse() {
            Some(stub) => Ok(Reach::UpTo {
                stub,
                draws: self.compared,
            }),
            None => Err(shown()),
        }
    }
}

/// A stub draws nothing. When C's call of a des function drew and the engine entered its
/// stub, the draws agree at best up to that entry: what matches after it matches by chance
/// (both draw a place with `get_location`). The n-th entry of a stub is C's n-th call, as
/// every entry before the first stub that skips draws is of a call that C made too.
fn part_at_skipped_call(report: &mut LevelReport, des: &BTreeMap<String, String>) {
    let mut entries: BTreeMap<&str, usize> = BTreeMap::new();
    let skipped = report.stubs.iter().find_map(|&(name, at)| {
        let nth = entries.entry(name).or_insert(0);
        *nth += 1;
        let drew = des.get(name)?.as_bytes().get(*nth - 1) == Some(&b'1');
        drew.then_some((name, *nth, at))
    });
    if let Some((name, nth, at)) = skipped.filter(|s| s.2 < report.compared) {
        report.parted = Some(format!(
            "draw {at}: C's call {nth} of {name} drew, and the engine has a stub of it"
        ));
        (report.compared, report.span) = (at, 0);
    }
}

pub(super) fn panic_text(p: &(dyn Any + Send)) -> String {
    if let Some(m) = p.downcast_ref::<TapeMiss>() {
        return m.rust.clone();
    }
    let text = p.downcast_ref::<String>().cloned();
    let text = text.or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()));
    text.unwrap_or_else(|| "a panic".into())
}

/// The marks a replay of `mode` goes between: the raw draws before it, and the segments
/// and the block it is compared with.
fn part(made: &Made, mode: LevelMode) -> (usize, usize, &Mark) {
    let mark = |k: &str| {
        made.mark(k)
            .unwrap_or_else(|| panic!("{}: no {k} mark", made.name))
    };
    match mode {
        LevelMode::Load => {
            let enter = mark("enter");
            (enter.draws, enter.at, mark("leave"))
        }
        LevelMode::Steps | LevelMode::Mklev => (0, 0, mark("end")),
    }
}

struct Run {
    world: SimulationWorld,
    log: Vec<Drawn>,
    used: usize,
    stubs: Vec<(&'static str, usize)>,
    panic: Option<String>,
}

type Engine<'a> = dyn FnMut(&mut SimulationWorld, &mut Vec<GameEvent>) + 'a;

fn run(t: &LevelTrace, mark: &Mark, raws: &[u64], ident: u32, engine: &mut Engine) -> Run {
    let mut world = t.start_world(mark, ident);
    let level = world
        .arena
        .actors
        .get(world.player_id)
        .map_or(1, |p| p.level);
    world.replay.tape.gen = Some(Box::new(RawGen {
        raws: raws.iter().copied().collect(),
        luck: world.player_luck,
        level,
        ..RawGen::default()
    }));
    world.begin_replay_stubs();
    let mut events = Vec::new();
    let out = catch_unwind(AssertUnwindSafe(|| engine(&mut world, &mut events)));
    let stubs = world.take_replay_stubs();
    let gen = world.replay.tape.gen.take().expect("the raw numbers");
    Run {
        world,
        log: gen.log,
        used: gen.used,
        stubs,
        panic: out.err().map(|p| panic_text(p.as_ref())),
    }
}

/// The next object number C had when the level began: C's at the block, less what the
/// engine used in a first run.
fn ident_of(t: &LevelTrace, mark: &Mark, raws: &[u64], engine: &mut Engine) -> u32 {
    let hero = super::world::lines(mark, "hero", "");
    let c = hero.first().map_or(0, |l| l.int("ident")) as u32;
    let first = run(t, mark, raws, 2, engine);
    c.saturating_sub(first.world.ident - 2).max(2)
}

/// Replays level `i` of the trace with `engine` for the engine's steps. `raws` is C's
/// generator of the level's seed from its start (`LevelTrace::raws_of`).
pub fn replay_level_with(
    t: &LevelTrace,
    i: usize,
    mode: LevelMode,
    raws: &[u64],
    engine: &mut Engine,
) -> LevelReport {
    let made = &t.levels[i];
    let (skip, from, mark) = part(made, mode);
    let raws = &raws[skip..];
    let ident = ident_of(t, mark, raws, engine);
    let done = run(t, mark, raws, ident, engine);
    let mut segs = &made.segs[from..mark.at];
    // before `getbones` a draw is the game's, not the level's
    let getbones = |s: &Seg| matches!(s, Seg::Draw(d) if d.file() == "bones.c");
    if let Some(at) = (mode != LevelMode::Load)
        .then(|| segs.iter().position(getbones))
        .flatten()
    {
        segs = &segs[at..];
    }
    let draws = compare_draws(segs, &done.log);
    let mut report = LevelReport::new(draws.c_draws);
    report.lead = usize::from(mode != LevelMode::Load);
    (report.compared, report.parted, report.span) = (draws.agreed, draws.parted, draws.span);
    (report.stubs, report.panic) = (done.stubs, done.panic);
    part_at_skipped_call(&mut report, &made.des);
    (report.diffs, report.skipped) = level_diffs(t, mark, &done.world);
    if report.parted.is_none() && done.used != mark.draws - skip {
        let c = mark.draws - skip;
        report
            .diffs
            .push(format!("raw draws: Rust {}, C {c}", done.used));
    }
    report
}

/// [`replay_level_with`] with the engine's own steps for `mode`.
pub fn replay_level(t: &LevelTrace, i: usize, mode: LevelMode, raws: &[u64]) -> LevelReport {
    let made = &t.levels[i];
    let (_, _, mark) = part(made, mode);
    let themes = mark.themes;
    let file = made
        .mark("enter")
        .map_or_else(String::new, |m| m.file.clone());
    let place = place_of(mark);
    let mut engine = |w: &mut SimulationWorld, events: &mut Vec<GameEvent>| match mode {
        LevelMode::Load => steps::load(w, &file, events),
        LevelMode::Steps => steps::whole(w, place, themes, events),
        LevelMode::Mklev => w.mklev(events),
    };
    replay_level_with(t, i, mode, raws, &mut engine)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stub with no world is named, with the draws before it.
    #[test]
    fn a_stub_without_a_world_is_named_at_its_draw() {
        let t = LevelTrace::parse(&crate::oracle::load("levels/splev-soko4-1"));
        crate::stubs::entered_stub("left_over");
        let mut engine = |w: &mut SimulationWorld, _: &mut Vec<GameEvent>| {
            w.rn2(3);
            w.rn2(2);
            crate::stubs::entered_stub("get_table_align");
            w.rn2(5);
        };
        let raws = vec![1; 64];
        let report = replay_level_with(&t, 0, LevelMode::Load, &raws, &mut engine);
        assert_eq!(report.stubs, [("get_table_align", 2)]);
    }

    /// The verdict of a replay whose numbers agreed for `agreed` draws.
    fn after_stubs(
        des: &[(&str, &str)],
        stubs: &[(&'static str, usize)],
        agreed: usize,
    ) -> Result<Reach, String> {
        let des = des.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        let mut report = LevelReport {
            c_draws: 100,
            compared: agreed,
            parted: Some(format!("draw {agreed}")),
            stubs: stubs.to_vec(),
            ..LevelReport::default()
        };
        part_at_skipped_call(&mut report, &des.collect());
        report.verdict()
    }

    #[test]
    fn a_match_after_a_stub_that_skips_cs_draws_is_no_agreement() {
        let up_to = |stub| Ok(Reach::UpTo { stub, draws: 3 });
        // splev-Tou-strt: the flip's draw met one of the monster's
        let got = after_stubs(&[("lspo_monster", "1")], &[("lspo_monster", 3)], 4);
        assert_eq!(got, up_to("lspo_monster"));
        // splev-Cav-loca: a trap's place draws met the object's
        let got = after_stubs(&[("lspo_object", "11")], &[("lspo_object", 3)], 7);
        assert_eq!(got, up_to("lspo_object"));
        // the second call drew, not the first: the parting is at the second entry
        let stubs = [("lspo_door", 1), ("lspo_door", 3)];
        assert_eq!(
            after_stubs(&[("lspo_door", "01")], &stubs, 7),
            up_to("lspo_door")
        );
        // a call that drew nothing in C, or a stub that is no des function, excuses nothing
        assert!(after_stubs(&[("lspo_door", "00")], &stubs, 7).is_err());
        assert!(after_stubs(&[("lspo_door", "11")], &[("rndtrap", 3)], 7).is_err());
    }

    #[test]
    fn a_traces_des_calls_are_read() {
        let t = LevelTrace::parse(&crate::oracle::load("levels/splev-Cav-loca"));
        let des = &t.levels[0].des;
        assert!(des["lspo_object"].starts_with('1'), "{des:?}");
        assert!(des["lspo_non_diggable"] == "0", "{des:?}");
    }
}

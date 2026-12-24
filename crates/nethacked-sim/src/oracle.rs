//! C oracle traces (`tests/oracle/traces`, format in `tests/oracle/README.md`)
//! and the replay tape: with a tape attached, each C-named draw of the world
//! takes the next recorded C draw instead of the RNG.

use std::collections::{BTreeMap, VecDeque};

use crate::progress::{A_CHA, A_CON, A_DEX, A_INT, A_STR, A_WIS};
use crate::world::SimulationWorld;

mod adapters;
mod attack_fields;
mod block;
mod calls;
mod compare;
mod endgame;
mod hero;
mod hero_magic;
mod hero_state;
pub mod isaac64;
mod level;
mod levels;
mod loader;
mod looks;
mod mhitm_rows;
mod mon_fields;
mod monsters;
mod objects;
mod risings;
mod rooms;
mod shop_state;
mod sq_things;
mod state;
mod tables;
mod terrain;
mod turns;

pub use adapters::stub_call;
pub use attack_fields::floor_order;
pub use block::block_of;
pub use calls::{
    replay_calls, CallArgs, CallDiff, CallOutcome, CallReport, CallRet, Diff, DiffKind,
};
pub use compare::level_diff;
pub use hero::{hero_diff, hero_fields, SKIPPED_HERO_FIELDS};
pub use level::{sq_diff, sq_fields};
pub use levels::{
    level_diffs, replay_dungeon, replay_dungeon_with, replay_level, replay_level_with, DungeonGame,
    LevelMode, LevelReport, LevelTrace, Made, Mark, Reach, Seg,
};
pub use loader::{mon_by_id, world_from_trace, world_with_skipped, Loader};
pub use mhitm_rows::{load_mhitm_table, replay_mhitm, MhitmRow};
pub use mon_fields::SKIPPED_MON_FIELDS;
pub use monsters::{mon_diff, mon_fields, MonLine};
pub use objects::SKIPPED_OBJ_FIELDS;
pub use state::{plane, Fields, StateLine};
pub use tables::{load_table, SightRow, Table, TableGroup};
pub use turns::{replay_turns, replay_turns_from, TurnDiff, TurnReport};

/// A parsed trace: `# key: value` header (the `end-` keys go to `end`, with
/// the prefix removed) and the body in C's order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trace {
    pub header: BTreeMap<String, String>,
    /// The state after the last recorded command, keyed like `header`.
    pub end: BTreeMap<String, String>,
    pub events: Vec<TraceEvent>,
}

/// One body line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TraceEvent {
    Rng(Draw),
    Msg(String),
    Ask(String),
    Menu(String),
    Win(String),
    /// `key o`, `yn l`, `ext quit`, `line ...`.
    Cmd(String),
    /// `step <name> ident=<n>`: C is about to run this step of `newgame`
    /// (`init_objects`, `role_init`, ...); `ident` is the id counter then.
    Step {
        name: String,
        ident: u64,
    },
    /// `draws <n>`: after a `step` the trace does not keep, the number of
    /// core RNG draws C made in it.
    Draws(u64),
    /// `probe <text>`: a line the kit's Lua printed (a type's look and
    /// knowledge, a pack object's fields); `key=value` pairs.
    Probe(String),
    /// A state line of the monster oracle (O5): `level sq mon mongone hero
    /// vitals call poss ret`. `tag` is the first word, `text` the rest,
    /// untouched; the loader (X3) gives each tag its types.
    State {
        tag: String,
        text: String,
    },
}

/// The tags of [`TraceEvent::State`].
pub const STATE_TAGS: [&str; 9] = [
    "level", "sq", "mon", "mongone", "hero", "vitals", "call", "poss", "ret",
];

/// `rng <func>(<args>)=<result> @<caller> <file>:<line>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draw {
    pub func: String,
    pub args: Vec<i64>,
    pub result: i64,
    /// `<caller> <file>:<line>`, e.g. `doopen_indir lock.c:904`.
    pub site: String,
}

impl Draw {
    /// The C source file of the call site, e.g. `lock.c`.
    pub fn file(&self) -> &str {
        let at = self.site.rsplit(' ').next().unwrap_or("");
        at.split(':').next().unwrap_or("")
    }

    fn call(&self) -> String {
        format!("{}({})", self.func, join(&self.args))
    }
}

fn join(args: &[i64]) -> String {
    let args: Vec<String> = args.iter().map(i64::to_string).collect();
    args.join(",")
}

/// Reads `tests/oracle/traces/<name>.trace` from the workspace root.
///
/// # Panics
///
/// Panics if the file is missing or a line does not parse.
pub fn load(name: &str) -> Trace {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle/traces");
    let path = format!("{dir}/{name}.trace");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    parse(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Parses a trace; the error names the first bad line.
pub fn parse(text: &str) -> Result<Trace, String> {
    let mut t = Trace::default();
    for (n, line) in text.lines().enumerate() {
        parse_line(&mut t, line).map_err(|e| format!("line {}: {e}: {line:?}", n + 1))?;
    }
    Ok(t)
}

fn parse_line(t: &mut Trace, line: &str) -> Result<(), String> {
    if let Some(h) = line.strip_prefix("# ") {
        let (k, v) = h.split_once(':').ok_or("header without ':'")?;
        let v = v.trim().to_string();
        match k.strip_prefix("end-") {
            Some(k) => t.end.insert(k.to_string(), v),
            None => t.header.insert(k.to_string(), v),
        };
        return Ok(());
    }
    let (tag, text) = line.split_once(' ').unwrap_or((line, ""));
    let text = text.to_string();
    let event = match tag {
        "rng" => TraceEvent::Rng(parse_draw(&text).ok_or("bad rng line")?),
        "msg" => TraceEvent::Msg(text),
        "ask" => TraceEvent::Ask(text),
        "menu" => TraceEvent::Menu(text),
        "win" => TraceEvent::Win(text),
        "cmd" => TraceEvent::Cmd(text),
        "step" => parse_step(&text).ok_or("bad step line")?,
        "draws" => TraceEvent::Draws(text.parse().map_err(|_| "bad draws line")?),
        "probe" => TraceEvent::Probe(text),
        t if STATE_TAGS.contains(&t) => TraceEvent::State {
            tag: t.to_string(),
            text,
        },
        _ => return Err("unknown line".into()),
    };
    t.events.push(event);
    Ok(())
}

/// `<name> ident=<n>`.
fn parse_step(s: &str) -> Option<TraceEvent> {
    let (name, ident) = s.split_once(" ident=")?;
    Some(TraceEvent::Step {
        name: name.to_string(),
        ident: ident.parse().ok()?,
    })
}

/// The `step` marks of `newgame`, in order, as `(name, ident)`.
pub fn steps(t: &Trace) -> Vec<(String, u64)> {
    let step = |e: &TraceEvent| match e {
        TraceEvent::Step { name, ident } => Some((name.clone(), *ident)),
        _ => None,
    };
    t.events.iter().filter_map(step).collect()
}

/// The `probe` lines, in order, without the tag.
pub fn probes(t: &Trace) -> Vec<String> {
    let probe = |e: &TraceEvent| match e {
        TraceEvent::Probe(p) => Some(p.clone()),
        _ => None,
    };
    t.events.iter().filter_map(probe).collect()
}

/// The value of `key` in a `probe` line's `key=value` pairs (a value in
/// double quotes may hold spaces; the quotes are dropped).
pub fn probe_field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let at = line.find(&format!(" {key}="))? + key.len() + 2;
    let rest = &line[at..];
    match rest.strip_prefix('"') {
        Some(q) => q.split_once('"').map(|(v, _)| v),
        None => Some(rest.split(' ').next().unwrap_or("")),
    }
}

fn parse_draw(s: &str) -> Option<Draw> {
    let (call, site) = s.split_once(" @")?;
    let (call, result) = call.rsplit_once('=')?;
    let (func, args) = call.strip_suffix(')')?.split_once('(')?;
    let args = args.split(',').map(|a| a.trim().parse().ok());
    // rn2 called through a pointer (rumors.c get_rnd_text) is logged by the raw draw's name
    let func = if func == "RND" { "rn2" } else { func };
    Some(Draw {
        func: func.to_string(),
        args: args.collect::<Option<Vec<i64>>>()?,
        result: result.parse().ok()?,
        site: site.to_string(),
    })
}

/// The `msg` lines, in order.
pub fn messages(t: &Trace) -> Vec<String> {
    let msg = |e: &TraceEvent| match e {
        TraceEvent::Msg(m) => Some(m.clone()),
        _ => None,
    };
    t.events.iter().filter_map(msg).collect()
}

/// The `rng` lines, in order.
pub fn draws(t: &Trace) -> Vec<Draw> {
    let draw = |e: &TraceEvent| match e {
        TraceEvent::Rng(d) => Some(d.clone()),
        _ => None,
    };
    t.events.iter().filter_map(draw).collect()
}

/// `St` as `^X` prints it, in the sim's encoding: `18/03` is 21, `18/**`
/// 118, `19`..`25` are 119..125.
fn strength(s: &str) -> i32 {
    match s.split_once('/') {
        Some((_, "**")) => 118,
        Some((b, x)) => num::<i32>(b) + num::<i32>(x),
        None => match num::<i32>(s) {
            n if n > 18 => n + 100,
            n => n,
        },
    }
}

fn num<T: std::str::FromStr>(s: &str) -> T {
    s.parse()
        .unwrap_or_else(|_| panic!("not a number in a trace header: {s:?}"))
}

/// Sets the hero's HP, Pw, level, experience, attributes, nutrition, moves
/// and Luck from the trace header, C's debug flags (`mongen`, `hunger`) and
/// the seer turn, which C drew before the recording: the moves of the
/// trace's first `allmain.c:415` draw.
///
/// # Panics
///
/// Panics if a key is missing or not a number, or there is no player actor.
pub fn hero_from_header(world: &mut SimulationWorld, t: &Trace) {
    let h = |k: &str| {
        t.header
            .get(k)
            .map(String::as_str)
            .unwrap_or_else(|| panic!("no {k}"))
    };
    // the caller's generated level stands in for C's, whose flags the header does not tell
    // (a vault of its own would draw in dosounds)
    world.level.flags = Default::default();
    let (hp, hpmax): (u32, u32) = (num(h("hp")), num(h("hpmax")));
    let level: u32 = num(h("xl"));
    let player = world.arena.actors.get_mut(world.player_id).expect("player");
    (player.hp, player.max_hp, player.level) = (hp, hpmax, level);
    (world.hero.base_hp, world.hero.base_max_hp) = (hp as i32, hpmax as i32);
    (world.player_pw, world.player_max_pw) = (num(h("pw")), num(h("pwmax")));
    let p = &mut world.progress;
    (p.exp, p.level_max) = (num(h("exp")), level);
    let keys = [
        (A_INT, "In"),
        (A_WIS, "Wi"),
        (A_DEX, "Dx"),
        (A_CON, "Co"),
        (A_CHA, "Ch"),
    ];
    p.attr_base[A_STR] = strength(h("St"));
    for (i, k) in keys {
        p.attr_base[i] = num(h(k));
    }
    p.attr_max = p.attr_base;
    world.player_nutrition = num(h("nutrition"));
    world.scheduler.turn = num(h("moves"));
    world.player_luck = num(h("luck"));
    let flags = t.header.get("debug_flags").map_or("", String::as_str);
    world.moveloop.debug_mongen = flags.contains("mongen=off");
    world.moveloop.debug_hunger = flags.contains("hunger=off");
    world.moveloop.seer_turn = seer_turn(t, world.scheduler.turn);
}

/// The moves at the trace's first `seer_turn` draw (each turn draws once
/// at `maybe_generate_rnd_mon`); `u64::MAX` if it has none.
fn seer_turn(t: &Trace, mut moves: u64) -> u64 {
    for d in draws(t) {
        if d.site.starts_with("maybe_generate_rnd_mon ") {
            moves += 1;
        } else if d.site == "moveloop_core allmain.c:415" {
            return moves;
        }
    }
    u64::MAX
}

/// The C draws a replay still has to take (`None`: no tape attached).
#[derive(Debug, Clone, Default)]
pub(crate) struct Tape {
    draws: Option<VecDeque<Draw>>,
    /// The world's own generator goes on after the last draw.
    open: bool,
    /// A draw that does not match unwinds with a [`TapeMiss`] instead of
    /// panicking (no message), for a replay that reports it.
    soft: bool,
    /// The draws taken so far.
    taken: usize,
    /// The draws are made from raw numbers and written down (a level replay).
    gen: Option<Box<levels::RawGen>>,
}

/// What a soft tape unwinds with when Rust's draw is not C's next one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapeMiss {
    /// The Rust draw and the place it was made.
    pub rust: String,
    /// C's next draw, `None` when C has none left.
    pub c: Option<Draw>,
}

impl Tape {
    /// The next C draw, if a tape is attached.
    ///
    /// # Panics
    ///
    /// Panics with the Rust caller and the C site when the next draw is
    /// another call, or when a tape that is not open is used up.
    #[track_caller]
    pub(crate) fn take(&mut self, func: &str, args: &[i64]) -> Option<i64> {
        if let Some(gen) = self.gen.as_mut() {
            let (value, logged) = gen.take(func, args, std::panic::Location::caller());
            self.taken += usize::from(logged);
            crate::stubs::tape_gave(self.taken);
            return Some(value);
        }
        let draws = self.draws.as_mut()?;
        if draws.is_empty() && self.open {
            return None;
        }
        let at = std::panic::Location::caller();
        let rust = format!("{func}({})", join(args));
        let Some(d) = draws.pop_front() else {
            if self.soft {
                let rust = format!("{rust} at {at}");
                std::panic::resume_unwind(Box::new(TapeMiss { rust, c: None }));
            }
            panic!("tape: Rust drew {rust} at {at}; C has no draw left");
        };
        if d.func != func || d.args != args {
            if self.soft {
                let rust = format!("{rust} at {at}");
                std::panic::resume_unwind(Box::new(TapeMiss { rust, c: Some(d) }));
            }
            panic!(
                "tape: Rust drew {rust} at {at}; C drew {}={} at {}",
                d.call(),
                d.result,
                d.site
            );
        }
        self.taken += 1;
        crate::stubs::tape_gave(self.taken);
        Some(d.result)
    }

    /// The draws taken so far.
    pub(crate) fn taken(&self) -> usize {
        self.taken
    }
}

/// The world's replay state: the tape and the raw draws.
#[derive(Debug, Clone, Default)]
pub(crate) struct Replay {
    pub(crate) tape: Tape,
    pub(crate) raw: RawDraws,
    /// C `wizard`: the game is played in the debug mode.
    pub(crate) wizard: bool,
    /// The stubs entered since the last take (M5a X1).
    pub(crate) entered: crate::stubs::StubLog,
}

/// Raw 64-bit draws that stand in for the world's primitive draw.
#[derive(Debug, Clone, Default)]
pub(crate) struct RawDraws(VecDeque<u64>);

impl RawDraws {
    pub(crate) fn next(&mut self) -> Option<u64> {
        self.0.pop_front()
    }
}

impl SimulationWorld {
    /// Takes `other`'s whole world and keeps this one's tape: a test's stand-in for an engine
    /// that makes C's level.
    pub fn adopt(&mut self, other: SimulationWorld) {
        let replay = std::mem::take(&mut self.replay);
        *self = other;
        self.replay = replay;
    }

    /// Raw 64-bit draws: while any are left, rn2(x) is C's RND(x) = next % x
    /// and rnd(x) = next % x + 1; the wrappers draw through them as usual.
    /// A tape, if attached, still wins.
    pub fn attach_raw(&mut self, raw: Vec<u64>) {
        self.replay.raw = RawDraws(raw.into());
    }

    /// Replays `draws`: from now on each C-named draw (`rn2`, `rnd`, `rnl`,
    /// `d`, `rne`, `rnz`; `rn1` is `rn2`) takes the next one.
    pub fn attach_tape(&mut self, draws: Vec<Draw>) {
        self.replay.tape = Tape {
            draws: Some(draws.into()),
            open: false,
            soft: false,
            taken: 0,
            gen: None,
        };
    }

    /// [`Self::attach_tape`] that does not panic on a draw that is not C's:
    /// the call unwinds with a [`TapeMiss`] (`std::panic::catch_unwind`).
    pub fn attach_soft_tape(&mut self, draws: Vec<Draw>) {
        self.attach_tape(draws);
        self.replay.tape.soft = true;
    }

    /// The draws the attached tape has given so far.
    pub fn tape_taken(&self) -> usize {
        self.replay.tape.taken
    }

    /// [`Self::attach_tape`], and the world's own draws after the last one: for
    /// a command whose rest (the monsters' moves) is not the trace's.
    pub fn attach_open_tape(&mut self, draws: Vec<Draw>) {
        self.attach_tape(draws);
        self.replay.tape.open = true;
    }

    /// Draws of the attached tape not taken yet (0 without a tape).
    pub fn tape_left(&self) -> usize {
        self.replay.tape.draws.as_ref().map_or(0, VecDeque::len)
    }

    /// The first of them, with C's function and line.
    pub(crate) fn tape_next(&self) -> Option<&Draw> {
        self.replay.tape.draws.as_ref()?.front()
    }
}

#[cfg(test)]
mod tests;

//! C oracle traces (`tests/oracle/traces`, format in `tests/oracle/README.md`)
//! and the replay tape: with a tape attached, each C-named draw of the world
//! takes the next recorded C draw instead of the RNG.

use std::collections::{BTreeMap, VecDeque};

use crate::progress::{A_CHA, A_CON, A_DEX, A_INT, A_STR, A_WIS};
use crate::world::SimulationWorld;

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
}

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
        _ => return Err("unknown line".into()),
    };
    t.events.push(event);
    Ok(())
}

fn parse_draw(s: &str) -> Option<Draw> {
    let (call, site) = s.split_once(" @")?;
    let (call, result) = call.rsplit_once('=')?;
    let (func, args) = call.strip_suffix(')')?.split_once('(')?;
    let args = args.split(',').map(|a| a.trim().parse().ok());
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
pub(crate) struct Tape(Option<VecDeque<Draw>>);

impl Tape {
    /// The next C draw, if a tape is attached.
    ///
    /// # Panics
    ///
    /// Panics with the Rust caller and the C site when the next draw is
    /// another call, or when the tape is used up.
    #[track_caller]
    pub(crate) fn take(&mut self, func: &str, args: &[i64]) -> Option<i64> {
        let draws = self.0.as_mut()?;
        let at = std::panic::Location::caller();
        let rust = format!("{func}({})", join(args));
        let Some(d) = draws.pop_front() else {
            panic!("tape: Rust drew {rust} at {at}; C has no draw left");
        };
        if d.func != func || d.args != args {
            panic!(
                "tape: Rust drew {rust} at {at}; C drew {}={} at {}",
                d.call(),
                d.result,
                d.site
            );
        }
        Some(d.result)
    }
}

/// The world's replay state: the tape and the raw draws.
#[derive(Debug, Clone, Default)]
pub(crate) struct Replay {
    pub(crate) tape: Tape,
    pub(crate) raw: RawDraws,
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
    /// Raw 64-bit draws: while any are left, rn2(x) is C's RND(x) = next % x
    /// and rnd(x) = next % x + 1; the wrappers draw through them as usual.
    /// A tape, if attached, still wins.
    pub fn attach_raw(&mut self, raw: Vec<u64>) {
        self.replay.raw = RawDraws(raw.into());
    }

    /// Replays `draws`: from now on each C-named draw (`rn2`, `rnd`, `rnl`,
    /// `d`, `rne`, `rnz`; `rn1` is `rn2`) takes the next one.
    pub fn attach_tape(&mut self, draws: Vec<Draw>) {
        self.replay.tape = Tape(Some(draws.into()));
    }

    /// Draws of the attached tape not taken yet (0 without a tape).
    pub fn tape_left(&self) -> usize {
        self.replay.tape.0.as_ref().map_or(0, VecDeque::len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THREE: &str = "# scenario: door-open-07\n\
        # end-moves: 2\n\
        rng rnl(20)=16 @doopen_indir lock.c:904\n\
        msg The door resists!\n\
        msg\n\
        cmd yn l\n";

    #[test]
    fn parses_header_end_keys_draws_and_text() {
        let t = parse(THREE).unwrap();
        assert_eq!(t.header["scenario"], "door-open-07");
        assert_eq!(t.end["moves"], "2");
        let rnl = Draw {
            func: "rnl".into(),
            args: vec![20],
            result: 16,
            site: "doopen_indir lock.c:904".into(),
        };
        assert_eq!(rnl.file(), "lock.c");
        assert_eq!(draws(&t), [rnl]);
        assert_eq!(messages(&t), ["The door resists!", ""]);
        assert_eq!(t.events[3], TraceEvent::Cmd("yn l".into()));
    }

    #[test]
    fn parses_two_argument_draws_and_rejects_unknown_lines() {
        let t = parse("rng d(2,6)=7 @dmgval weapon.c:283").unwrap();
        assert_eq!(draws(&t)[0].args, [2, 6]);
        assert!(parse("rng rn2(5)").is_err());
        assert!(parse("bogus").unwrap_err().contains("line 1"));
    }

    #[test]
    fn strength_reads_as_x_prints_it() {
        let got: Vec<i32> = ["3", "18", "18/03", "18/**", "19", "25"]
            .map(strength)
            .into();
        assert_eq!(got, [3, 18, 21, 118, 119, 125]);
    }

    #[test]
    fn a_tape_returns_c_results_and_counts_down() {
        let mut w = SimulationWorld::new_with_seed(5);
        let t = parse("rng rnl(20)=16 @a lock.c:1\nrng rn2(19)=3 @b attrib.c:2").unwrap();
        w.attach_tape(draws(&t));
        assert_eq!(w.rnl(20), 16);
        assert_eq!(w.tape_left(), 1);
        assert_eq!(w.rn1(19, 10), 13);
        assert_eq!(w.tape_left(), 0);
    }

    #[test]
    #[should_panic(expected = "C drew rnl(20)=16 at a lock.c:1")]
    fn a_tape_panics_on_another_call() {
        let mut w = SimulationWorld::new_with_seed(5);
        w.attach_tape(draws(&parse("rng rnl(20)=16 @a lock.c:1").unwrap()));
        w.rn2(20);
    }

    #[test]
    #[should_panic(expected = "C has no draw left")]
    fn a_used_up_tape_panics() {
        let mut w = SimulationWorld::new_with_seed(5);
        w.attach_tape(Vec::new());
        w.rnd(6);
    }
}

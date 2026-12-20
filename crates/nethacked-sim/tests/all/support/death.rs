//! The deaths of a trace (D1, D2): the world before the command, the line of
//! the death, the draws after it, and what C left. The traces record no call
//! of `xkilled` or `monkilled`; a death is found by its line.
#![allow(dead_code)] // each test file uses its part

use std::panic::{catch_unwind, AssertUnwindSafe};

use nethacked_sim::oracle::{self, Draw, Loader, StateLine, TraceEvent};
use nethacked_sim::{Coord, GameEvent, SimulationWorld};

/// The callers of the draws that come after a death: the hero's passive, the
/// monsters' turn, the new turn, and what other cards port (a pet's
/// growth). A gas spore's explosion (`mon_explodes`) is the death's own.
pub const AFTER: [&str; 22] = [
    "distfleeck",
    "mattacku",
    "mcalcmove",
    "maybe_generate_rnd_mon",
    "regen_hp",
    "moveloop_core",
    "disturb",
    "m_move",
    "passive",
    "dochug",
    "dog_move",
    "dog_goal",
    "mon_regen",
    "unstuck",
    "grow_up",
    "mhitm_knockback",
    "hitmu",
    "m_everyturn_effect",
    "gethungry",
    "breamm",
    "set_apparxy",
    "dochugw",
];

/// One death of a trace, found by its line.
#[derive(Clone)]
pub struct Death {
    pub trace: String,
    /// The game turn of the command.
    pub turn: u64,
    /// The world before the command.
    pub world: SimulationWorld,
    /// The square the hero struck at with `F`, if she did.
    pub target: Option<Coord>,
    /// The line of the death, and C's lines after it up to its first draw
    /// that is not the death's.
    pub said: Vec<String>,
    /// The draws after the line, to the end of the command.
    pub draws: Vec<Draw>,
    /// How many of them are the death's.
    pub own: usize,
    /// The state lines C wrote after the command.
    pub after: Vec<StateLine>,
    /// The lines of the command that `is_death` took.
    pub deaths_in_command: usize,
    /// Which of them this one is, from 0.
    pub nth: usize,
}

impl Death {
    /// The `m_id`s that left `fmon` in the command.
    pub fn gone(&self) -> Vec<u32> {
        let gone = self.after.iter().filter(|l| l.tag == "mongone");
        gone.map(|l| l.word_int(0).expect("an id") as u32).collect()
    }

    /// The state line of the square `at` after the command.
    pub fn square(&self, at: Coord) -> Option<&StateLine> {
        self.after.iter().rev().find(|l| {
            l.tag == "sq" && l.word_int(0) == Ok(at.x as i64) && l.word_int(1) == Ok(at.y as i64)
        })
    }

    /// The last line of a tag after the command.
    pub fn last(&self, tag: &str) -> Option<&StateLine> {
        self.after.iter().rev().find(|l| l.tag == tag)
    }
}

fn caller(d: &Draw) -> &str {
    d.site.split_whitespace().next().unwrap_or("")
}

/// The square `F` and a direction key strike at.
fn struck(hero: Coord, key: &str) -> Option<Coord> {
    let (dx, dy) = match key {
        "h" => (-1, 0),
        "j" => (0, 1),
        "k" => (0, -1),
        "l" => (1, 0),
        "y" => (-1, -1),
        "u" => (1, -1),
        "b" => (-1, 1),
        "n" => (1, 1),
        _ => return None,
    };
    let x = (hero.x as i64 + dx) as usize;
    let y = (hero.y as i64 + dy) as usize;
    Some(Coord::new_unchecked(x, y))
}

/// The deaths of `trace` whose line `is_death` takes, each with the world
/// before its command.
pub fn deaths(trace: &str, is_death: fn(&str) -> bool) -> Vec<Death> {
    deaths_with(trace, is_death, &AFTER, None)
}

/// [`deaths`] whose own draws end at the first draw of a caller in `after`,
/// and begin, with `from`, at the first draw of that caller after the line.
pub fn deaths_with(
    trace: &str,
    is_death: fn(&str) -> bool,
    after: &[&str],
    from: Option<&str>,
) -> Vec<Death> {
    let t = oracle::load(trace);
    let ev = &t.events;
    let starts: Vec<usize> = (0..ev.len())
        .filter(|&i| {
            matches!(ev[i], TraceEvent::Cmd(_))
                && (i == 0 || !matches!(ev[i - 1], TraceEvent::Cmd(_)))
        })
        .collect();
    let mut l = Loader::new(&t);
    let mut out = Vec::new();
    let mut done = 0;
    for (n, &s) in starts.iter().enumerate() {
        for e in &ev[done..s] {
            l.apply_event(e);
        }
        l.end_group();
        done = s;
        let e = starts.get(n + 1).copied().unwrap_or(ev.len());
        let how = (is_death, after, from);
        out.extend(deaths_of_command(trace, &l.world, &ev[s..e], how));
    }
    out
}

/// How [`deaths_with`] finds a death: its line, where its draws end and
/// where they begin.
type How<'a> = (fn(&str) -> bool, &'a [&'a str], Option<&'a str>);

fn deaths_of_command(
    trace: &str,
    world: &SimulationWorld,
    cmd: &[TraceEvent],
    (is_death, after_set, from): How<'_>,
) -> Vec<Death> {
    let keys: Vec<&str> = cmd
        .iter()
        .map_while(|e| match e {
            TraceEvent::Cmd(c) => Some(c.as_str()),
            _ => None,
        })
        .collect();
    let target = match keys.as_slice() {
        ["key F", dir] => struck(world.hero_coord(), dir.trim_start_matches("key ")),
        _ => None,
    };
    let after: Vec<StateLine> = cmd
        .iter()
        .filter_map(|e| match e {
            TraceEvent::State { tag, text } => StateLine::parse(tag, text).ok(),
            _ => None,
        })
        .collect();
    let lines: Vec<usize> = (0..cmd.len())
        .filter(|&i| matches!(&cmd[i], TraceEvent::Msg(m) if is_death(m)))
        .collect();
    lines
        .iter()
        .enumerate()
        .map(|(nth, &k)| {
            let first = from.and_then(|f| {
                let at = cmd[k + 1..]
                    .iter()
                    .position(|e| matches!(e, TraceEvent::Rng(d) if caller(d) == f));
                at.map(|i| k + 1 + i)
            });
            let k = first.map_or(k, |i| i - 1);
            let rest = &cmd[k + 1..];
            let stop = rest
                .iter()
                .position(|e| matches!(e, TraceEvent::Rng(d) if after_set.contains(&caller(d))))
                .unwrap_or(rest.len());
            let draws: Vec<Draw> = rest
                .iter()
                .filter_map(|e| match e {
                    TraceEvent::Rng(d) => Some(d.clone()),
                    _ => None,
                })
                .collect();
            let own = rest[..stop]
                .iter()
                .filter(|e| matches!(e, TraceEvent::Rng(_)))
                .count();
            let said = cmd[if first.is_some() { k + 1 } else { k }..k + 1 + stop]
                .iter()
                .filter_map(|e| match e {
                    TraceEvent::Msg(m) => Some(m.clone()),
                    _ => None,
                })
                .collect();
            Death {
                trace: trace.to_string(),
                turn: world.scheduler.turn,
                world: world.clone(),
                target,
                said,
                draws,
                own,
                after: after.clone(),
                deaths_in_command: lines.len(),
                nth,
            }
        })
        .collect()
}

/// What a replay of a death gave: its lines, the draws it took, the world,
/// and the stub of another lane it stopped in, if it did.
pub struct Replayed {
    pub world: SimulationWorld,
    pub said: Vec<String>,
    pub taken: usize,
    pub stub: Option<&'static str>,
}

/// Runs `call` on the world of `death`, with C's draws after the line on a
/// tape that refuses any other.
pub fn replay(
    death: &Death,
    call: impl FnOnce(&mut SimulationWorld, &mut Vec<GameEvent>),
) -> Result<Replayed, String> {
    let mut w = death.world.clone();
    let m5c = w.m5c_level();
    w.attach_soft_tape(death.draws.clone());
    w.take_entered_stubs();
    let mut ev = Vec::new();
    let r = catch_unwind(AssertUnwindSafe(|| call(&mut w, &mut ev)));
    // a draw refused after a stub of another lane: compared up to the stub
    let stub = w.take_entered_stubs_but_m5c(m5c).first().map(|s| s.0);
    if let (Err(e), None) = (&r, stub) {
        let why = e
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| format!("draw {} is not C's", w.tape_taken()));
        return Err(why);
    }
    let said = ev
        .into_iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text),
            _ => None,
        })
        .collect();
    let taken = w.tape_taken();
    Ok(Replayed {
        world: w,
        said,
        taken,
        stub,
    })
}

/// [`replay`], and the draws and lines are C's: the death took its own draws
/// and no other, and said what C said.
pub fn agrees(
    death: &Death,
    call: impl FnOnce(&mut SimulationWorld, &mut Vec<GameEvent>),
) -> Replayed {
    let at = format!("{} turn {}", death.trace, death.turn);
    let r = replay(death, call).unwrap_or_else(|e| panic!("{at}: {e}"));
    if r.stub.is_some() {
        // C's next draw is the stub's: what came before it is C's, the
        // rest is replayed at F1
        let next = death.draws.get(r.taken).map(caller);
        assert_eq!(next, r.stub, "{at}: draw {} in a stub", r.taken);
        assert!(death.said.starts_with(&r.said), "{at}: {:?}", r.said);
        return r;
    }
    let sites: Vec<&str> = death.draws.iter().map(|d| d.site.as_str()).collect();
    assert_eq!(
        r.taken,
        death.own,
        "{at}: draws {:?}",
        &sites[..death.own.max(r.taken).min(sites.len())]
    );
    assert_eq!(r.said, death.said, "{at}");
    r
}

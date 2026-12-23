//! A level trace read into its parts: the dungeon's block, each level made (`cmd mklv`),
//! C's draws as runs between the marks, and the state lines after each mark.

use std::collections::BTreeMap;

use super::super::{Draw, Trace, TraceEvent};
use super::dungeon::DungeonGame;
use crate::world::SimulationWorld;

/// C's draws as the trace keeps them: a `rng` line, or a run of a compacted trace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seg {
    Draw(Draw),
    /// `level drawhash n= hash= each=`: FNV-1a 64 of the lines `<call>=<result>\n`, and
    /// each line's own modulo 4093.
    Hash {
        n: usize,
        hash: u64,
        each: Vec<u16>,
    },
}

/// A `level mark` line and the block of state lines after it.
#[derive(Debug, Clone, Default)]
pub struct Mark {
    /// `enter`, `leave` or `end`.
    pub kind: String,
    /// The level file of `enter` and `leave`, `-` for a maze without one.
    pub file: String,
    /// Raw draws since `mklev`'s first reseed.
    pub draws: usize,
    pub core: u64,
    pub seed: u64,
    pub themes: bool,
    /// The order of `align` in the dungeon's themes before the level, if they were loaded.
    pub align: Option<[String; 3]>,
    /// The segments of the level before this mark.
    pub at: usize,
    /// The `level` `sq` `mon` `hero` `vitals` lines after the mark.
    pub block: Vec<TraceEvent>,
}

/// One level of the trace.
#[derive(Debug, Clone, Default)]
pub struct Made {
    /// What `mklv` was given.
    pub name: String,
    pub segs: Vec<Seg>,
    pub marks: Vec<Mark>,
    /// `level des`: by des function, `1` for each of its calls in C that drew, else `0`, in
    /// the order of the calls.
    pub des: BTreeMap<String, String>,
}

impl Made {
    pub fn mark(&self, kind: &str) -> Option<&Mark> {
        self.marks.iter().find(|m| m.kind == kind)
    }
}

/// A level trace.
#[derive(Debug, Clone)]
pub struct LevelTrace {
    pub header: BTreeMap<String, String>,
    pub dungeons: Vec<DungeonGame>,
    pub levels: Vec<Made>,
    /// The trace without its events: what the hero's header is read from.
    pub(super) head: Trace,
}

fn hex(s: &str) -> u64 {
    u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or_else(|e| panic!("{s}: {e}"))
}

/// `each=`: two digits of 64 for each draw (scripts/oracle/levels.py).
fn shorts(text: &str) -> Vec<u16> {
    const DIGITS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz+/";
    let digit = |c: u8| {
        let at = DIGITS.bytes().position(|d| d == c);
        at.unwrap_or_else(|| panic!("each: {text}")) as u16
    };
    let pairs = text.as_bytes().chunks(2);
    pairs.map(|p| digit(p[0]) << 6 | digit(p[1])).collect()
}

fn words(text: &str) -> BTreeMap<&str, &str> {
    text.split_whitespace()
        .filter_map(|w| w.split_once('='))
        .collect()
}

fn mark_of(text: &str, at: usize) -> Mark {
    let w = words(text);
    let get = |k: &str| {
        *w.get(k)
            .unwrap_or_else(|| panic!("mark without {k}: {text}"))
    };
    let n = |k: &str| get(k).parse().unwrap_or_else(|e| panic!("{k}: {e}"));
    Mark {
        kind: text.split(' ').nth(1).unwrap_or("").to_string(),
        file: get("file").to_string(),
        draws: n("draws"),
        core: hex(get("core")),
        seed: get("seed").parse().unwrap_or_else(|e| panic!("seed: {e}")),
        themes: get("themes") == "1",
        align: w.get("align").and_then(|a| {
            let order: Vec<String> = a.split(',').map(str::to_string).collect();
            order.try_into().ok()
        }),
        at,
        block: Vec::new(),
    }
}

#[derive(Default)]
struct Reader {
    dungeons: Vec<DungeonGame>,
    levels: Vec<Made>,
    /// The last mark takes the state lines that follow it.
    open: bool,
}

impl Reader {
    fn event(&mut self, e: &TraceEvent) {
        match e {
            TraceEvent::Rng(d) => self.seg(Seg::Draw(d.clone())),
            TraceEvent::State { tag, text } => self.state(tag, text, e),
            TraceEvent::Cmd(c) => {
                if let Some(name) = c.strip_prefix("mklv ") {
                    self.open = false;
                    let name = name.to_string();
                    self.levels.push(Made {
                        name,
                        ..Made::default()
                    });
                }
            }
            _ => {}
        }
    }

    /// A draw of the level being made; those before the first `mklv` are the game's.
    fn seg(&mut self, seg: Seg) {
        self.open = false;
        if let Some(level) = self.levels.last_mut() {
            level.segs.push(seg);
        }
    }

    fn state(&mut self, tag: &str, text: &str, e: &TraceEvent) {
        if tag == "level" && text.starts_with("dgn ") {
            return DungeonGame::line(&mut self.dungeons, &text[4..]);
        }
        if tag == "level" && text.starts_with("drawhash ") {
            let w = words(text);
            let n = w["n"].parse().unwrap_or_else(|e| panic!("drawhash n: {e}"));
            let hash = hex(w["hash"]);
            let each = shorts(w.get("each").copied().unwrap_or_default());
            return self.seg(Seg::Hash { n, hash, each });
        }
        let Some(level) = self.levels.last_mut() else {
            return;
        };
        if tag == "level" && text.split(' ').next() == Some("des") {
            self.open = false;
            let calls = words(text).into_iter();
            level.des = calls.map(|(k, v)| (k.into(), v.into())).collect();
            return;
        }
        if tag == "level" && text.starts_with("mark ") {
            level.marks.push(mark_of(text, level.segs.len()));
            self.open = true;
        } else if self.open {
            level
                .marks
                .last_mut()
                .expect("a mark")
                .block
                .push(e.clone());
        }
    }
}

impl LevelTrace {
    /// The parts of a trace of `levels/`.
    ///
    /// # Panics
    ///
    /// Panics on a `mark`, `drawhash` or `dgn` line that does not parse.
    pub fn parse(t: &Trace) -> Self {
        let mut reader = Reader::default();
        for e in &t.events {
            reader.event(e);
        }
        LevelTrace {
            header: t.header.clone(),
            dungeons: reader.dungeons,
            levels: reader.levels,
            head: Trace {
                header: t.header.clone(),
                ..Trace::default()
            },
        }
    }

    /// The raw numbers a replay of level `i` needs: the seed of its marks, and how many
    /// (a replay that goes wrong may draw more than C did).
    pub fn raws_of(&self, i: usize) -> (u64, usize) {
        let marks = &self.levels[i].marks;
        let most = marks.iter().map(|m| m.draws).max().unwrap_or(0);
        (marks.first().map_or(0, |m| m.seed), most + 20_000)
    }

    /// The world that the lines of the mark's block make, and what the loader left out.
    pub fn c_world(&self, mark: &Mark) -> (SimulationWorld, super::super::Loader) {
        let mut loader = super::super::Loader::new(&self.head);
        for e in &mark.block {
            loader.apply_event(e);
        }
        loader.end_group();
        super::install::rest(&mut loader, mark);
        (loader.world.clone(), loader)
    }
}

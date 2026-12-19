//! The table `tests/oracle/mhitm/mhitm.rows` (O7): each row is one call of a
//! `mhitm_ad_*` handler of uhitm.c on a staged world. [`load_mhitm_table`]
//! reads the rows; [`replay_mhitm`] runs a Rust handler on a clone of the staged
//! world and compares its draws, messages, changed lines and `MhitmData`.

use std::collections::BTreeSet;

use nethacked_arena::ActorId;
use nethacked_types::{Attack, AttackType, DamageType};

use super::calls::{CallOutcome, CallReport, CallRet, Capture, Diff, DiffKind, Touched};
use super::compare::finish_call;
use super::loader::{mon_by_id, Loader};
use super::state::{Fields, StateLine};
use super::{Draw, Trace, TraceEvent};
use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::mon_types::MAttk;
use crate::world::SimulationWorld;

/// One row: the staged world, what C did and what it left in `mhitm_data`.
#[derive(Clone)]
pub struct MhitmRow {
    /// The number after `case`.
    pub case: usize,
    /// The handler: `rust` for `mhitm_ad_rust`.
    pub handler: String,
    /// `hvm` (hero hits monster), `mvh` (monster hits hero), `mvm`.
    pub branch: String,
    /// The defender wears a cloak of protection.
    pub mc: bool,
    /// The defender resists the damage type.
    pub resist: bool,
    /// The core generator was seeded with it before the call.
    pub seed: u64,
    /// `mattk->aatyp`, `adtyp`, `damn`, `damd` as C's numbers.
    pub aatyp: i64,
    pub adtyp: i64,
    pub damn: i64,
    pub damd: i64,
    /// `m_id` of the attacker and the defender, 0 for the hero.
    pub magr: u32,
    pub mdef: u32,
    /// `mhm` before the call (`damage` 4, `dieroll` 10).
    pub damage: i32,
    pub dieroll: i32,
    /// What C drew and said in the call.
    pub draws: Vec<Draw>,
    pub msgs: Vec<String>,
    /// The state lines that changed in the call.
    pub changed: Vec<StateLine>,
    /// The hero lines with a pack that the kit's cleanup wrote after the call:
    /// the pack C's hero holds when the next row is staged (a cloak of
    /// protection staged for the row is off again). Apart from `changed`, which
    /// the call's own comparison reads (F150).
    pub cleaned: Vec<StateLine>,
    /// `mhm` after the call.
    pub mhm: MhitmData,
    before: Loader,
}

impl MhitmRow {
    /// The staged world, before the call.
    pub fn world(&self) -> &SimulationWorld {
        &self.before.world
    }

    /// The actor of `m_id` (0 is the hero) in `w`.
    fn actor(&self, w: &SimulationWorld, m_id: u32) -> ActorId {
        match m_id {
            0 => w.player_id,
            n => mon_by_id(w, n).unwrap_or_else(|| panic!("case {}: no monster {n}", self.case)),
        }
    }

    /// `magr` in `w`: the hero when C's is `&gy.youmonst`.
    pub fn magr_in(&self, w: &SimulationWorld) -> ActorId {
        self.actor(w, self.magr)
    }

    /// `mdef` in `w`.
    pub fn mdef_in(&self, w: &SimulationWorld) -> ActorId {
        self.actor(w, self.mdef)
    }

    /// `mattk` with the row's attack type and dice and the damage type `ad`
    /// the handler is for (the row has C's `adtyp` number only).
    pub fn attack(&self, ad: DamageType) -> Attack {
        Attack {
            at: attack_type(self.aatyp),
            ad,
            n: self.damn as u8,
            d: self.damd as u8,
        }
    }

    /// `struct mhitm_data` as C stages it before the call.
    pub fn mhm_before(&self) -> MhitmData {
        MhitmData {
            damage: self.damage,
            dieroll: self.dieroll,
            ..Default::default()
        }
    }
}

/// C `AT_*` (monattk.h:12-27) as the engine's type; `AT_NONE` is `Passive`.
fn attack_type(n: i64) -> AttackType {
    use AttackType as A;
    match n {
        0 => A::Passive,
        1 => A::Claw,
        2 => A::Bite,
        3 => A::Kick,
        4 => A::Butt,
        5 => A::Touch,
        6 => A::Sting,
        7 => A::Hug,
        10 => A::Spit,
        11 => A::Engulf,
        12 => A::Breath,
        13 => A::Explode,
        14 => A::Boom,
        15 => A::Gaze,
        16 => A::Tentacle,
        254 => A::Weapon,
        255 => A::Magic,
        other => panic!("not an AT_ number: {other}"),
    }
}

fn parse_mhm(line: &StateLine) -> MhitmData {
    let n = |k: &str| line.int(k);
    MhitmData {
        damage: n("damage") as i32,
        hitflags: MAttk(n("hitflags") as u32),
        done: n("done") != 0,
        permdmg: n("permdmg") != 0,
        specialdmg: n("specialdmg") as i32,
        dieroll: n("dieroll") as i32,
    }
}

fn open_row(line: &StateLine, before: Loader) -> MhitmRow {
    let n = |k: &str| line.int(k);
    let word = |i: usize| line.words.get(i).cloned().unwrap_or_default();
    MhitmRow {
        case: word(0).parse().expect("a case number"),
        handler: word(1),
        branch: word(2),
        mc: n("mc") != 0,
        resist: n("resist") != 0,
        seed: n("seed") as u64,
        aatyp: n("aatyp"),
        adtyp: n("adtyp"),
        damn: n("damn"),
        damd: n("damd"),
        magr: n("magr") as u32,
        mdef: n("mdef") as u32,
        damage: n("damage") as i32,
        dieroll: n("dieroll") as i32,
        draws: Vec::new(),
        msgs: Vec::new(),
        changed: Vec::new(),
        cleaned: Vec::new(),
        mhm: MhitmData::default(),
        before,
    }
}

/// Where in a row the reader is.
#[derive(PartialEq)]
enum Part {
    Staging,
    Call,
    Cleanup,
}

/// Reads `tests/oracle/mhitm/mhitm.rows`.
///
/// # Panics
///
/// Panics if the file is missing or a line does not parse.
pub fn load_mhitm_table() -> Vec<MhitmRow> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/oracle/mhitm/mhitm.rows"
    );
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    parse_rows(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn parse_rows(text: &str) -> Result<Vec<MhitmRow>, String> {
    let mut l = Loader::new(&Trace::default());
    l.timers = true; // the kit of O7 wrote every row
    let (mut rows, mut part, mut row): (Vec<MhitmRow>, _, Option<MhitmRow>) =
        (Vec::new(), Part::Staging, None);
    for (n, raw) in text.lines().enumerate() {
        let (tag, rest) = raw.split_once(' ').unwrap_or((raw, ""));
        let at = |e: String| format!("line {}: {e}", n + 1);
        match tag {
            "case" => {
                l.end_group();
                let line = StateLine::parse(tag, rest).map_err(at)?;
                (row, part) = (Some(open_row(&line, l.clone())), Part::Call);
            }
            "rng" | "msg" => {
                let r = row
                    .as_mut()
                    .ok_or_else(|| at("a draw outside a case".into()))?;
                // `rng 10 rn2(5)=2 @...`: the kit numbers a row's draws; the number is no part
                // of the function's name
                let numbered = rest
                    .split_once(' ')
                    .filter(|(n, _)| n.parse::<u32>().is_ok());
                let line = match (tag, numbered) {
                    ("rng", Some((_, draw))) => format!("rng {draw}"),
                    _ => raw.to_string(),
                };
                let t = super::parse(&line).map_err(at)?;
                match t.events.into_iter().next() {
                    Some(TraceEvent::Rng(d)) => r.draws.push(d),
                    Some(TraceEvent::Msg(m)) => r.msgs.push(m),
                    _ => return Err(at("not a draw or a message".into())),
                }
            }
            "mhm" => {
                let line = StateLine::parse(tag, rest).map_err(at)?;
                row.as_mut()
                    .ok_or_else(|| at("mhm outside a case".into()))?
                    .mhm = parse_mhm(&line);
            }
            "cleanup" => part = Part::Cleanup,
            "end" => {
                rows.extend(row.take());
                part = Part::Staging;
            }
            _ => {
                let line = StateLine::parse(tag, rest).map_err(at)?;
                keep_line(&mut l, &part, row.as_mut(), line);
            }
        }
    }
    Ok(rows)
}

/// A state line of a row: the loader takes it, and the row keeps the lines of
/// the call and the cleanup's pack.
fn keep_line(l: &mut Loader, part: &Part, row: Option<&mut MhitmRow>, line: StateLine) {
    l.apply(&line);
    match (part, row) {
        // The kit's lines are deltas against what it wrote last: the next row
        // starts from them (GR9-14).
        (Part::Call, Some(r)) => r.changed.push(line),
        (Part::Cleanup, Some(r)) if line.tag == "hero" && line.fields.contains_key("pack") => {
            r.cleaned.push(line);
        }
        _ => {}
    }
}

/// The compared `mhm` of a call, as the diff names it.
fn mhm_diff(got: &MhitmData, want: &MhitmData) -> Option<Diff> {
    (got != want).then(|| Diff {
        kind: DiffKind::Return,
        text: format!("mhm: C {want:?}, Rust {got:?}"),
    })
}

/// Runs `f` on a clone of the row's staged world, with the row's draws on a
/// tape, and compares what it did with what C did: the draws, the messages,
/// the lines the call changed, and `mhm` after it. `f` returns `mhm` and the
/// events of the call. Fields the engine cannot hold are in `skipped`.
pub fn replay_mhitm<F>(row: &MhitmRow, mut f: F) -> CallReport
where
    F: FnMut(&mut SimulationWorld, &MhitmRow) -> (MhitmData, Vec<GameEvent>),
{
    let mut expected = row.before.clone();
    let mut touched = Touched::default();
    for line in &row.changed {
        expected.apply(line);
        touched.note(line);
    }
    expected.end_group();
    let name = format!("mhitm_ad_{}", row.handler);
    let call = StateLine {
        tag: "call".into(),
        words: vec![name.clone(), row.magr.to_string()],
        fields: Fields::new(),
    };
    let cap = Capture {
        line: call,
        event: row.case,
        depth: 0,
        before: row.before.world.clone(),
        draws: row.draws.clone(),
        msgs: row.msgs.clone(),
        poss: Vec::new(),
        touched,
        ret: StateLine::default(),
    };
    let mut report = CallReport {
        function: name,
        ..Default::default()
    };
    let mut run = |w: &mut SimulationWorld, _: &_| {
        let (mhm, events) = f(w, row);
        let mut out = CallOutcome::new(CallRet::Void, events);
        out.extra.extend(mhm_diff(&mhm, &row.mhm));
        out
    };
    finish_call(&mut report, &mut run, &expected, cap, Some("-".into()));
    report.skipped = expected.skipped.iter().cloned().collect::<BTreeSet<_>>();
    report
}

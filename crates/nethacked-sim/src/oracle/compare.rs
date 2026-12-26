//! The end of a call of `replay_calls`: run the Rust function on the clone
//! and compare what it did with what C did.

use std::any::Any;
use std::collections::{BTreeSet, HashMap};
use std::panic::{catch_unwind, AssertUnwindSafe};

use nethacked_arena::{ItemLocation, ItemRecord};
use nethacked_types::Coord;
use serde_json::{json, Value};

use super::calls::{
    CallArgs, CallDiff, CallOutcome, CallReport, CallRet, Capture, Diff, DiffKind, Touched,
};
use super::hero::{compare_hero, hero_fields, vflags};
use super::level::sq_diff;
use super::loader::{mon_by_id, Loader};
use super::mon_fields::born_and_died;
use super::monsters::{compare_mon, mon_fields};
use super::rooms::room_lines;
use super::state::Fields;
use super::TapeMiss;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

fn diff(kind: DiffKind, text: String) -> Diff {
    Diff { kind, text }
}

/// Runs one captured call and files it in the report.
pub(super) fn finish_call<F>(
    report: &mut CallReport,
    f: &mut F,
    l: &Loader,
    c: Capture,
    ret: Option<String>,
) where
    F: FnMut(&mut SimulationWorld, &CallArgs) -> CallOutcome,
{
    let call = report.calls;
    report.calls += 1;
    let mut world = c.before.clone();
    let args = c.args(&world);
    world.attach_soft_tape(c.draws.clone());
    world.take_entered_stubs();
    let run = catch_unwind(AssertUnwindSafe(|| f(&mut world, &args)));
    let log = world.take_entered_stubs_at();
    let (taken, left) = (world.tape_taken(), world.tape_left());
    let first = match &run {
        Err(p) => match p.downcast_ref::<TapeMiss>() {
            Some(m) if m.c.is_none() => First::DrawPastC,
            Some(_) => First::Draw,
            None => First::Panic,
        },
        Ok(_) if left > 0 => First::Draw,
        Ok(_) => First::Other,
    };
    let diffs = match run {
        Err(payload) => vec![unwound(payload)],
        Ok(out) => {
            if out.results.is_empty() {
                let names = c.ret.fields.keys().map(|k| format!("ret.{k}"));
                report.skipped.extend(names);
            }
            let mut d = compare_outcome(&out, &world, &c, ret.as_deref(), left);
            d.extend(compare_state(&world, l, &c.touched));
            d
        }
    };
    if diffs.is_empty() {
        report.agreed += 1;
        return;
    }
    let d = CallDiff {
        call,
        event: c.event,
        entered: log.iter().map(|(s, _)| s.to_string()).collect(),
        draws_agreed: taken,
        diffs,
    };
    let excuse = excusing_stubs(&log, first, taken);
    for name in &excuse {
        let calls = report.entered.entry(name.to_string()).or_default();
        calls.push(d.clone());
    }
    if excuse.is_empty() {
        report.differed.push(d);
    }
}

/// The kind of a call's first difference.
#[derive(Clone, Copy, PartialEq, Eq)]
enum First {
    /// Rust drew where C had no draw left.
    DrawPastC,
    /// A draw that is not C's next, or C's draws that Rust did not make.
    Draw,
    /// A panic that is not a draw.
    Panic,
    /// Every draw agreed: the return, a message or the state differs.
    Other,
}

/// The stubs that can account for a call's first difference (GR10-8). A stub
/// does less than C's function: it leaves out C's draws, messages and changes
/// of state, or its result sends the caller elsewhere at once. So a draw that
/// went wrong is a stub's only when the stub was entered after the last draw
/// that agreed; a draw Rust makes after C's last one, and a panic, are the
/// call's own; a difference with every draw agreed is any stub's it entered.
fn excusing_stubs(
    log: &[(&'static str, usize)],
    first: First,
    taken: usize,
) -> BTreeSet<&'static str> {
    let at = |p: usize| match first {
        First::DrawPastC | First::Panic => false,
        First::Draw => p == taken,
        First::Other => p <= taken,
    };
    log.iter()
        .filter(|(_, p)| at(*p))
        .map(|(s, _)| *s)
        .collect()
}

/// What a call that unwound says: a draw that is not C's, or a panic.
pub(super) fn unwound(payload: Box<dyn Any + Send>) -> Diff {
    if let Some(m) = payload.downcast_ref::<TapeMiss>() {
        let c = m.c.as_ref().map_or("no draw left".to_string(), |d| {
            format!("{}({:?})={} at {}", d.func, d.args, d.result, d.site)
        });
        return diff(DiffKind::Draw, format!("Rust drew {}; C: {c}", m.rust));
    }
    let text = payload.downcast_ref::<String>().cloned();
    let text = text.or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()));
    diff(DiffKind::Panic, text.unwrap_or_else(|| "a panic".into()))
}

fn compare_outcome(
    out: &CallOutcome,
    w: &SimulationWorld,
    c: &Capture,
    ret: Option<&str>,
    left: usize,
) -> Vec<Diff> {
    let mut d = Vec::new();
    let got = match out.ret {
        CallRet::Void => "-".to_string(),
        CallRet::Int(n) => n.to_string(),
        CallRet::Mon(None) => "0".to_string(),
        CallRet::Mon(Some(id)) => w
            .arena
            .actors
            .get(id)
            .map_or("?".into(), |a| a.mon.m_id.to_string()),
    };
    if ret != Some(got.as_str()) {
        d.push(diff(
            DiffKind::Return,
            format!("C returned {}, Rust {got}", ret.unwrap_or("nothing")),
        ));
    }
    if left > 0 {
        d.push(diff(
            DiffKind::Draw,
            format!("C made {left} draws Rust did not"),
        ));
    }
    let rust_msgs: Vec<&str> = out
        .events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    if rust_msgs != c.msgs.iter().map(String::as_str).collect::<Vec<_>>() {
        d.push(diff(
            DiffKind::Message,
            format!("C {:?}, Rust {rust_msgs:?}", c.msgs),
        ));
    }
    d.extend(ret_fields(out, c));
    d.extend(out.extra.iter().cloned());
    if let Some(poss) = &out.poss {
        if *poss != c.poss {
            d.push(diff(
                DiffKind::Poss,
                format!("C {:?}, Rust {poss:?}", c.poss),
            ));
        }
    }
    d
}

/// The things Rust changed that the expected world does not have, and the
/// things the call's lines name.
#[derive(Default)]
struct Changes {
    mons: BTreeSet<u32>,
    sqs: BTreeSet<(usize, usize)>,
    hero: bool,
    vitals: BTreeSet<i64>,
    orphans: Vec<String>,
}

enum Owner {
    Mon(u32),
    Hero,
    Sq(Coord),
}

fn owner(w: &SimulationWorld, item: &ItemRecord) -> Option<Owner> {
    let mut at = item.location.clone();
    while let ItemLocation::InContainer(p) = at {
        at = w.arena.items.get(p)?.location.clone();
    }
    match at {
        ItemLocation::CarriedBy(a) if a == w.player_id => Some(Owner::Hero),
        ItemLocation::CarriedBy(a) => Some(Owner::Mon(w.arena.actors.get(a)?.mon.m_id)),
        ItemLocation::Floor(c) => Some(Owner::Sq(c)),
        _ => None,
    }
}

fn note(ch: &mut Changes, o: Option<Owner>) {
    match o {
        Some(Owner::Mon(m)) => drop(ch.mons.insert(m)),
        Some(Owner::Hero) => ch.hero = true,
        Some(Owner::Sq(c)) => drop(ch.sqs.insert((c.x, c.y))),
        None => {}
    }
}

/// The items Rust changed. An item is matched by its C id; one that has none
/// (`o_id` 0) is matched by its whole record. An item that is in no place
/// (Limbo) and is not in the expected world is named in `orphans`, and
/// the owner it had in the expected world is compared.
fn changed_items(got: &SimulationWorld, exp: &SimulationWorld, ch: &mut Changes) {
    let items = |w: &SimulationWorld| -> Vec<ItemRecord> {
        w.arena.items.iter().map(|(_, i)| i.clone()).collect()
    };
    let (g, e) = (items(got), items(exp));
    // C keeps what is used up on `billobjs`, what is under the floor on
    // `buriedobjlist` and what leaves the level on `migrating_objs`: chains
    // that no line shows
    let bound = [got.worn.uball, got.worn.uchain];
    let on_hidden_chain = |item: &ItemRecord| {
        // what is in a box is where the box is
        let mut top = item;
        while let ItemLocation::InContainer(id) = top.location {
            let Some(b) = got.arena.items.get(id) else {
                return false;
            };
            top = b;
        }
        let is_top = |id| got.arena.items.get(id) == Some(top);
        match top.location {
            ItemLocation::Buried(_) => true,
            ItemLocation::Migrating => {
                let packs = got.migrating.iter().flat_map(|m| m.pack.iter().copied());
                let objs = got.carry.migrating_objs.iter().map(|m| m.item);
                objs.chain(packs).any(is_top)
            }
            // C's OBJ_FREE: the ball and the chain of a hero who is swallowed
            ItemLocation::Limbo if bound.into_iter().flatten().any(is_top) => true,
            _ => got.level.billobjs.iter().any(|id| is_top(*id)),
        }
    };
    let same = |a: &ItemRecord, b: &ItemRecord| {
        if a.obj.o_id != 0 {
            a.obj.o_id == b.obj.o_id
        } else {
            a == b
        }
    };
    for item in &g {
        let twin = e.iter().find(|x| same(item, x));
        if twin != Some(item) {
            note(ch, owner(got, item));
            if let Some(t) = twin {
                note(ch, owner(exp, t));
            }
            if twin.is_none() && owner(got, item).is_none() && !on_hidden_chain(item) {
                ch.orphans.push(format!(
                    "item o_id {} ({:?}) is in no place",
                    item.obj.o_id, item.location
                ));
            }
        }
    }
    for item in e.iter().filter(|x| !g.iter().any(|y| same(y, x))) {
        note(ch, owner(exp, item));
    }
}

fn changed_squares(got: &SimulationWorld, exp: &SimulationWorld, ch: &mut Changes) {
    let (g, e) = (&got.level, &exp.level);
    for x in 0..g.tiles.len() {
        for y in 0..g.tiles[x].len() {
            let c = Coord::new_unchecked(x, y);
            let differ = g.tiles[x][y] != e.tiles[x][y]
                || g.lit_at(c) != e.lit_at(c)
                || g.traps.get(&c) != e.traps.get(&c)
                || g.engravings.get(&c) != e.engravings.get(&c)
                || g.sq.get(&c) != e.sq.get(&c);
            if differ {
                ch.sqs.insert((x, y));
            }
        }
    }
}

fn changes(got: &SimulationWorld, exp: &SimulationWorld, t: &Touched) -> Changes {
    let mut ch = Changes {
        mons: t.mons.clone(),
        sqs: t.sqs.clone(),
        hero: t.hero,
        ..Default::default()
    };
    ch.vitals.extend(&t.vitals);
    let id_of = |w: &SimulationWorld| -> HashMap<u32, nethacked_arena::ActorRecord> {
        let all = w.arena.actors.iter().filter(|(id, _)| *id != w.player_id);
        all.map(|(_, a)| (a.mon.m_id, a.clone())).collect()
    };
    let (g, e) = (id_of(got), id_of(exp));
    ch.mons.extend(
        g.iter()
            .filter(|(m, a)| e.get(m) != Some(a))
            .map(|(m, _)| *m),
    );
    ch.mons.extend(e.keys().filter(|m| !g.contains_key(m)));
    changed_items(got, exp, &mut ch);
    changed_squares(got, exp, &mut ch);
    ch.hero |= hero_fields(got) != hero_fields(exp);
    for (k, v) in got.births.iter().chain(exp.births.iter()) {
        let _ = v;
        if born_and_died(got, *k) != born_and_died(exp, *k) {
            ch.vitals.insert(k.0 as i64);
        }
    }
    let differ = |(k, _): &(&_, &u8)| got.mvflags(**k) != exp.mvflags(**k);
    let both = got.mvflags.iter().chain(exp.mvflags.iter());
    ch.vitals
        .extend(both.filter(differ).map(|(m, _)| i64::from(m.0)));
    ch
}

fn fmt(f: &Fields, k: &str) -> String {
    f.get(k).map_or("0".to_string(), Value::to_string)
}

fn kind_of(field: &str) -> DiffKind {
    if field.contains('[') || field.ends_with(".len") {
        DiffKind::Object
    } else {
        DiffKind::Mon
    }
}

fn mon_diffs(got: &SimulationWorld, l: &Loader, m: u32) -> Vec<Diff> {
    let want = l.mons.get(&m);
    let have = mon_by_id(got, m).map(|id| mon_fields(got, id));
    match (want, have) {
        (None, None) => vec![],
        (Some(_), None) => vec![diff(
            DiffKind::Mon,
            format!("mon {m}: C has it, Rust has not"),
        )],
        (None, Some(_)) => vec![diff(
            DiffKind::Mon,
            format!("mon {m}: Rust has it, C has not"),
        )],
        (Some(w), Some(g)) => compare_mon(&g, w)
            .into_iter()
            .map(|n| {
                diff(
                    kind_of(&n),
                    format!("mon {m} {n}: C {}, Rust {}", fmt(w, &n), fmt(&g, &n)),
                )
            })
            .collect(),
    }
}

/// The parts of the level that differ between two worlds: its rooms (as the `level room` lines
/// write them), doors, stairs and teleport ban.
pub fn level_diff(got: &SimulationWorld, exp: &SimulationWorld) -> Vec<&'static str> {
    level_parts(got, exp, true)
}

/// As `level_diff`; without `clouds` the regions are left to the `sq` lines, as in a trace older
/// than the `level regions` lines.
fn level_parts(got: &SimulationWorld, exp: &SimulationWorld, clouds: bool) -> Vec<&'static str> {
    let (g, e) = (&got.level, &exp.level);
    // the lines tell of no stasis, so that one which is over is as good as none
    let flags = |w: &SimulationWorld| {
        let mut f = w.level.flags;
        f.stasis_until *= i64::from(f.stasis_until >= got.scheduler.turn as i64);
        f
    };
    [
        ("rooms", room_lines(got) == room_lines(exp)),
        ("doors", g.doors == e.doors),
        ("stairs_up", g.stairs_up == e.stairs_up),
        ("stairs_down", g.stairs_down == e.stairs_down),
        ("noteleport", g.no_teleport == e.no_teleport),
        ("flags", flags(got) == flags(exp)),
        ("dest", (g.updest, g.dndest) == (e.updest, e.dndest)),
        ("regions", !clouds || g.regions == e.regions),
    ]
    .into_iter()
    .filter(|(_, same)| !same)
    .map(|(name, _)| name)
    .collect()
}

/// The cloud over a square, as the `region` of its `sq` line has it: `{}` when it is gone.
fn region_diff(got: &SimulationWorld, c: Coord, model: &Fields) -> Option<Diff> {
    let want = model.get("region")?;
    let region = got.visible_region_at(c).map(|i| &got.level.regions[i]);
    let has = region.map_or(
        json!({}),
        |r| json!({ "gas": i64::from(r.arg != 0), "glyph": r.glyph, "ttl": r.ttl }),
    );
    let text = format!("sq {},{} region: C {want}, Rust {has}", c.x, c.y);
    (has != *want).then(|| diff(DiffKind::Square, text))
}

/// What differs between `got` and the world the lines of the trace made
/// (`l`): the entities the lines name, and every one Rust changed.
pub(super) fn compare_state(got: &SimulationWorld, l: &Loader, t: &Touched) -> Vec<Diff> {
    let ch = changes(got, &l.world, t);
    let mut out = Vec::new();
    for m in &ch.mons {
        out.extend(mon_diffs(got, l, *m));
    }
    for (x, y) in &ch.sqs {
        let model = l.sq_model(*x, *y);
        out.extend(region_diff(got, Coord::new_unchecked(*x, *y), &model));
        for n in sq_diff(got, Coord::new_unchecked(*x, *y), &model) {
            let kind = if n.contains('[') {
                DiffKind::Object
            } else {
                DiffKind::Square
            };
            out.push(diff(kind, format!("sq {x},{y} {n}")));
        }
    }
    out.extend(
        level_parts(got, &l.world, l.level_timers.is_some())
            .into_iter()
            .filter(|part| l.tells(part, got))
            .map(|name| diff(DiffKind::Square, format!("level {name}"))),
    );
    let timers = l.timers_diff(got).into_iter();
    out.extend(timers.map(|t| diff(DiffKind::Object, format!("level {t}"))));
    out.extend(ch.orphans.iter().map(|t| diff(DiffKind::Object, t.clone())));
    if ch.hero && !l.hero.is_empty() {
        for n in compare_hero(&hero_fields(got), &l.hero) {
            out.push(diff(DiffKind::Hero, format!("hero {n}")));
        }
    }
    for s in &ch.vitals {
        let key = nethacked_data::MonsterSpeciesId(*s as u16);
        let (e, g) = (
            (born_and_died(&l.world, key), vflags(&l.world, key)),
            (born_and_died(got, key), vflags(got, key)),
        );
        if e != g {
            out.push(diff(
                DiffKind::Vitals,
                format!("vitals {s}: C {e:?}, Rust {g:?}"),
            ));
        }
    }
    out
}

/// The result fields of C's `ret` line against what the adapter computed.
/// An adapter that computes none leaves them unchecked (`skipped` names them).
fn ret_fields(out: &CallOutcome, c: &Capture) -> Vec<Diff> {
    if out.results.is_empty() {
        return Vec::new();
    }
    let mut d = Vec::new();
    for (k, v) in &c.ret.fields {
        let want = v.as_i64();
        match out.results.get(k) {
            Some(got) if Some(*got) == want => {}
            got => d.push(diff(
                DiffKind::Return,
                format!("ret {k}: C {v}, Rust {got:?}"),
            )),
        }
    }
    d
}

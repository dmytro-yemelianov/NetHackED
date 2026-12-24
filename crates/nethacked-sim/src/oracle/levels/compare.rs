//! An engine's level against C's block: squares, lists, monsters and objects.

use std::collections::{BTreeMap, BTreeSet};

use nethacked_arena::{is_boulder, ItemLocation};

use nethacked_types::{Coord, Tile, COLNO, ROWNO};
use serde_json::Value;

use super::super::attack_fields::{kind_of_function, BURN_OBJECT, HATCH_EGG};
use super::super::level::typ_of;
use super::super::monsters::{compare_mon, mon_fields};
use super::super::objects::compare_chain;
use super::super::terrain::list_lines;
use super::super::{floor_order, mon_by_id, sq_diff, Loader};
use super::rooms::{all, Found};
use super::trace::{LevelTrace, Mark};
use super::world::lines;
use crate::walls::SDOOR;
use crate::world::SimulationWorld;

/// Takes from C's expectation the timers the engine has no kind for, and names them.
pub(super) fn drop_unheld(v: &mut Value, skipped: &mut BTreeSet<String>) {
    match v {
        Value::Array(list) => list.iter_mut().for_each(|v| drop_unheld(v, skipped)),
        Value::Object(o) => {
            if let Some(Value::Array(timers)) = o.get_mut("timers") {
                timers.retain(|t| {
                    let f = t[0].as_i64().unwrap_or(0);
                    let made = f != BURN_OBJECT && kind_of_function(f).is_some();
                    let held = f == HATCH_EGG || made;
                    if !held {
                        skipped.insert(format!("obj.timers (function {f})"));
                    }
                    held
                });
                if timers.is_empty() {
                    o.remove("timers");
                }
            }
            o.values_mut().for_each(|v| drop_unheld(v, skipped));
        }
        _ => {}
    }
}

/// `leave` is before `set_wall_state` (mklev.c:1569): an `SDOOR`'s low bits are still its
/// door's mask there, which is no wall mode.
fn squares(f: &mut Found, w: &SimulationWorld, c: &Loader, leave: bool) {
    let mut seen = w.clone();
    for x in 1..COLNO {
        for y in 0..ROWNO {
            // a branch's stairs are C's STAIRS: where they lead is compared with the stairs
            let at = Coord::new_unchecked(x, y);
            if let Tile::BranchStairs { up, .. } = *seen.level.get_tile(at) {
                seen.level.set_tile(at, Tile::Stairs { up });
            }
        }
    }
    for x in 1..COLNO {
        for y in 0..ROWNO {
            let at = Coord::new_unchecked(x, y);
            let mut model = c.sq_model(x, y);
            model
                .values_mut()
                .for_each(|v| drop_unheld(v, &mut f.skipped));
            // `sq_diff` takes a staircase's way from `stairs_up`, one square: here it is
            // C's way of each square (rm.h LA_UP)
            let up = model.get("flags").and_then(Value::as_i64).unwrap_or(0) & 1 != 0;
            let none = Coord::new_unchecked(0, 0);
            seen.level.stairs_up = if up { at } else { none };
            let mut d = sq_diff(&seen, at, &model);
            if leave && model.get("typ").and_then(Value::as_i64) == Some(i64::from(SDOOR)) {
                f.skipped.insert("SDOOR wall mode".into());
                d.retain(|field| field != "wall_mode");
            }
            if d.is_empty() {
                continue;
            }
            let (typ, flags) = typ_of(w.level.get_tile(at));
            let (c_typ, c_flags) = (&model["typ"], &model["flags"]);
            f.diffs.push(format!(
                "sq {x},{y} {}: Rust typ={typ} flags={flags}, C typ={c_typ} flags={c_flags}",
                d.join(",")
            ));
        }
    }
}

fn monsters(f: &mut Found, w: &SimulationWorld, c: &Loader, mark: &Mark) {
    let want: Vec<u32> = (lines(mark, "mon", ""))
        .iter()
        .filter(|l| l.int("offlevel") == 0)
        .filter_map(|l| l.word_int(0).ok().map(|n| n as u32))
        .collect();
    let got: Vec<u32> = (w.fmon().into_iter())
        .map(|id| w.arena.actors[id].mon.m_id)
        .collect();
    f.list("fmon", &got, &want);
    for m in want {
        let (Some(a), Some(b)) = (mon_by_id(w, m), mon_by_id(&c.world, m)) else {
            continue;
        };
        let (got, model) = (mon_fields(w, a), mon_fields(&c.world, b));
        for key in compare_mon(&got, &model) {
            let (g, m_) = (got.get(&key), model.get(&key));
            f.diffs.push(format!("mon {m} {key}: Rust {g:?}, C {m_:?}"));
        }
        let pack = |v: Option<&Value>| v.and_then(Value::as_array).cloned().unwrap_or_default();
        let path = format!("mon {m} minvent");
        let (g, m_) = (pack(got.get("minvent")), pack(model.get("minvent")));
        f.diffs.extend(compare_chain(&g, &m_, &path));
    }
}

/// `fobj`'s order. A boulder that something lies under is left out: `relink` numbers it anew
/// to keep it on top of its pile, so the engine cannot hold its place in `fobj`.
fn floor(f: &mut Found, w: &SimulationWorld, c: &Loader, mark: &Mark) {
    let Some(line) = lines(mark, "level", "floor").into_iter().next() else {
        return;
    };
    let mut piles: BTreeMap<(usize, usize), Vec<(bool, i64)>> = BTreeMap::new();
    for (_, i) in c.world.arena.items.iter() {
        if let ItemLocation::Floor(at) = i.location {
            let item = (is_boulder(i), i.obj.o_id as i64);
            piles.entry((at.x, at.y)).or_default().push(item);
        }
    }
    let over: BTreeSet<i64> = (piles.values())
        .filter(|p| p.iter().any(|o| !o.0))
        .flat_map(|p| p.iter().filter(|o| o.0).map(|o| o.1))
        .collect();
    if !over.is_empty() {
        f.skipped
            .insert("level.floor order of a boulder over a pile".into());
    }
    let kept = |list: Vec<i64>| list.into_iter().filter(|o| !over.contains(o)).collect();
    let want: Vec<i64> = (line.words.iter().skip(1))
        .filter_map(|w| w.parse().ok())
        .collect();
    let (got, want): (Vec<i64>, Vec<i64>) = (kept(floor_order(w)), kept(want));
    f.list("floor order", &got, &want);
}

/// What differs between the world `w` made and C's block of `mark`, and the fields that
/// cannot be compared.
pub fn level_diffs(
    t: &LevelTrace,
    mark: &Mark,
    w: &SimulationWorld,
) -> (Vec<String>, BTreeSet<String>) {
    let (_, c) = t.c_world(mark);
    let mut f = Found {
        diffs: Vec::new(),
        skipped: c.skipped.clone(),
    };
    squares(&mut f, w, &c, mark.kind == "leave");
    all(&mut f, w, mark);
    monsters(&mut f, w, &c, mark);
    let [regions, timers] = list_lines(w);
    let [c_regions, c_timers] = list_lines(&c.world);
    f.check("regions", regions, c_regions);
    f.check("timers", timers, c_timers);
    floor(&mut f, w, &c, mark);
    // the newgame of C's game has births of its own (the pet) before the level
    f.skipped.insert("vitals".into());
    (f.diffs, f.skipped)
}

//! The fields of the attack lanes in the state lines (card X2): a minion's
//! `emin`, a long worm's `wtail`, the timers of an object, and the floor's
//! order (`level floor`).

use nethacked_arena::{ActorId, ActorRecord, ItemId, ItemLocation};
use nethacked_types::Coord;
use serde_json::{json, Value};

use super::state::Fields;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::world::SimulationWorld;

/// C `mextra->emin` as `emin={"min_align":n,"renegade":0|1}` (O7).
pub(super) fn emin_json(a: &ActorRecord) -> Option<Value> {
    let e = a.mon.emin.as_ref()?;
    Some(json!({"min_align": e.min_align, "renegade": e.renegade as i64}))
}

/// Sets `emin` from a line that has the field (all lines when `full`).
pub(super) fn apply_emin(a: &mut ActorRecord, f: &Fields, full: bool) {
    if !(full || f.contains_key("emin")) {
        return;
    }
    a.mon.emin = f.get("emin").and_then(Value::as_object).map(|o| {
        let n = |k: &str| o.get(k).and_then(Value::as_i64).unwrap_or(0);
        nethacked_arena::Emin {
            parentmid: 0, // the trace does not write it
            min_align: n("min_align") as i8,
            renegade: n("renegade") != 0,
        }
    });
}

/// C `wtails`, `wgrowtime` of a long worm as `wtail={"grow":n,"sq":[[x,y]...]}`:
/// the tail end first, up to the square of the head (worm.c; the engine keeps
/// the segments head first).
pub(super) fn wtail_json(w: &SimulationWorld, id: ActorId) -> Option<Value> {
    let n = w.arena.actors[id].mon.wormno as usize;
    let segs = w
        .worms
        .segments
        .get(n)
        .filter(|s| n != 0 && !s.is_empty())?;
    let sq: Vec<Value> = segs.iter().rev().map(|c| json!([c.x, c.y])).collect();
    Some(json!({"grow": w.worms.growtime[n], "sq": sq}))
}

/// Sets the segments of the worm's slot from `wtail`.
pub(super) fn apply_wtail(w: &mut SimulationWorld, id: ActorId, f: &Fields) {
    let n = w.arena.actors[id].mon.wormno as usize;
    let Some(t) = f.get("wtail").and_then(Value::as_object) else {
        return;
    };
    assert!(
        n != 0 && n < w.worms.segments.len(),
        "wtail of a monster with no wormno"
    );
    let at = |p: &Value, j: usize| p.get(j).and_then(Value::as_u64).unwrap_or(0) as usize;
    let sq = t
        .get("sq")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let segs = sq
        .iter()
        .rev()
        .map(|p| Coord::new_unchecked(at(p, 0), at(p, 1)));
    w.worms.segments[n] = segs.collect();
    w.worms.growtime[n] = t.get("grow").and_then(Value::as_i64).unwrap_or(0);
}

/// C timeout.h `HATCH_EGG`: the time of an egg is its own field.
pub(super) const HATCH_EGG: i64 = 5;
/// C timeout.h `BURN_OBJECT`: the engine runs one a trace gives it, and begins
/// none itself.
pub(super) const BURN_OBJECT: i64 = 4;

/// C timeout.h `enum timeout_types`, the timers the engine holds.
pub(super) fn kind_of_function(function: i64) -> Option<ObjectTimerKind> {
    match function {
        0 => Some(ObjectTimerKind::RotOrganic),
        1 => Some(ObjectTimerKind::RotCorpse),
        2 => Some(ObjectTimerKind::ReviveMonster),
        3 => Some(ObjectTimerKind::ZombifyMon),
        BURN_OBJECT => Some(ObjectTimerKind::BurnObject),
        8 => Some(ObjectTimerKind::MeltIceAway),
        _ => None,
    }
}

pub(super) fn function_of_kind(k: ObjectTimerKind) -> i64 {
    match k {
        ObjectTimerKind::RotOrganic => 0,
        ObjectTimerKind::RotCorpse => 1,
        ObjectTimerKind::ReviveMonster => 2,
        ObjectTimerKind::ZombifyMon => 3,
        ObjectTimerKind::BurnObject => 4,
        ObjectTimerKind::HatchEgg => HATCH_EGG,
        ObjectTimerKind::FigTransform => 6,
        ObjectTimerKind::ShrinkGlob => 7,
        ObjectTimerKind::MeltIceAway => 8,
    }
}

/// Starts the timers `timers=[[function,turn]...]` of an object; a function the
/// engine has no timer for is named in `skipped`.
pub(super) fn start_timers(
    w: &mut SimulationWorld,
    id: ItemId,
    list: &Value,
    skipped: &mut std::collections::BTreeSet<String>,
) {
    for t in list.as_array().into_iter().flatten() {
        let (f, turn) = (t[0].as_i64().unwrap_or(0), t[1].as_u64());
        match kind_of_function(f) {
            Some(kind) => drop(w.start_object_timer_at(ObjectTimerTarget::Active(id), kind, turn)),
            None if f == HATCH_EGG => w.arena.items[id].obj.hatch_at = turn.unwrap_or(0),
            None => drop(skipped.insert(format!("obj.timers (function {f})"))),
        }
    }
}

/// The `timers` of an object as the trace writes them, by function.
pub(super) fn timers_json(w: &SimulationWorld, id: ItemId) -> Option<Value> {
    let mut list: Vec<(i64, u64)> = (w.object_timers.entries().iter())
        .filter(|t| t.target == ObjectTimerTarget::Active(id))
        .map(|t| (function_of_kind(t.kind), t.due))
        .collect();
    let hatch_at = w.arena.items[id].obj.hatch_at;
    list.extend((hatch_at != 0).then_some((HATCH_EGG, hatch_at)));
    list.sort();
    (!list.is_empty()).then(|| {
        list.iter()
            .map(|(f, d)| json!([f, d]))
            .collect::<Vec<_>>()
            .into()
    })
}

/// `level floor <o_id>...`: puts the floor in `fobj`'s order, the head first
/// (each object goes to the head of its pile and of the list, the last first).
pub(super) fn floor_in_fobj_order(w: &mut SimulationWorld, o_ids: &[i64]) {
    for o in o_ids.iter().rev() {
        let found = w.arena.items.iter().find(|(_, i)| i.obj.o_id as i64 == *o);
        let Some((id, item)) = found else { continue };
        if let ItemLocation::Floor(_) = item.location {
            let at = item.location.clone();
            w.arena.set_location(id, at);
        }
    }
}

/// The floor's objects in `fobj`'s order (the newest link first), as `level
/// floor` writes their `o_id`.
pub fn floor_order(w: &SimulationWorld) -> Vec<i64> {
    let mut floor: Vec<_> = (w.arena.items.iter())
        .filter(|(_, i)| matches!(i.location, ItemLocation::Floor(_)))
        .map(|(_, i)| (std::cmp::Reverse(i.link), i.obj.o_id as i64))
        .collect();
    floor.sort();
    floor.into_iter().map(|(_, o)| o).collect()
}

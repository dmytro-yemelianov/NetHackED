//! The fields of the `hero` line of M7c's state: what forms, steeds, leashes
//! and tools read (scripts/oracle/orcforms.h `orc_hero_forms`, `@forms`). A
//! trace without them is read as before.

use nethacked_types::{ActorId, ItemId};
use serde_json::{json, Value};

use super::loader::mon_by_id;
use super::state::Fields;
use crate::world::SimulationWorld;

type Get = fn(&SimulationWorld) -> i64;
type Set = fn(&mut SimulationWorld, i64);

/// The key of `gt.trapinfo`, an object of its own.
pub(super) const TRAPINFO: &str = "trapinfo";

/// The numbers among them.
pub(super) const NUMS5: [(&str, Get, Set); 8] = [
    (
        "unweapon",
        |w| w.marks.unweapon.into(),
        |w, v| w.marks.unweapon = v != 0,
    ),
    (
        "ucreamed",
        |w| w.plight.ucreamed.into(),
        |w, v| w.plight.ucreamed = v as u32,
    ),
    ("ugallop", |w| w.hero.ugallop, |w, v| w.hero.ugallop = v),
    // context.polearm.hitmon as its m_id, 0 for none; a monster that comes
    // after the line is bound by `bind`
    (
        "hitmon",
        |w| mid_of(w, w.marks.polearm_hitmon),
        |w, v| w.marks.polearm_hitmon = mon_by_id(w, v as u32),
    ),
    (
        "snickersnee_turn",
        |w| w.marks.snickersnee_turn,
        |w, v| w.marks.snickersnee_turn = v,
    ),
    (
        "hero_seq",
        |w| w.marks.hero_seq,
        |w, v| w.marks.hero_seq = v,
    ),
    (
        "stethoscope_seq",
        |w| w.marks.stethoscope_seq,
        |w, v| w.marks.stethoscope_seq = v,
    ),
    (
        "bcrestriction",
        |w| w.marks.bc_restriction.into(),
        |w, v| w.marks.bc_restriction = v as i32,
    ),
];

fn mid_of(w: &SimulationWorld, who: Option<ActorId>) -> i64 {
    who.and_then(|id| w.arena.actors.get(id))
        .map_or(0, |a| i64::from(a.mon.m_id))
}

fn item_of(w: &SimulationWorld, o_id: i64) -> Option<ItemId> {
    let mut items = w.arena.items.iter();
    items.find_map(|(id, i)| (o_id != 0 && i64::from(i.obj.o_id) == o_id).then_some(id))
}

/// What a `hero` line names by number, once its monsters and objects are in
/// the world.
pub(super) fn bind(w: &mut SimulationWorld, f: &Fields) {
    if let Some(m_id) = f.get("hitmon").and_then(Value::as_i64) {
        w.marks.polearm_hitmon = mon_by_id(w, m_id as u32);
    }
    if let Some(t) = f.get(TRAPINFO) {
        let int = |k: &str| t.get(k).and_then(Value::as_i64).unwrap_or(0);
        w.marks.trapinfo = crate::hero_marks::TrapInfo {
            tobj: item_of(w, int("tobj")),
            tx: int("tx") as i32,
            ty: int("ty") as i32,
            time_needed: int("time_needed") as i32,
            force_bungle: int("force_bungle") != 0,
        };
    }
}

/// `trapinfo` as the line writes it.
pub(super) fn fields(w: &SimulationWorld, f: &mut Fields) {
    let t = &w.marks.trapinfo;
    let item = t.tobj.and_then(|id| w.arena.items.get(id));
    let tobj = item.map_or(0, |i| i.obj.o_id);
    let value = json!({"tobj": tobj, "tx": t.tx, "ty": t.ty,
        "time_needed": t.time_needed, "force_bungle": i64::from(t.force_bungle)});
    f.insert(TRAPINFO.into(), value);
}

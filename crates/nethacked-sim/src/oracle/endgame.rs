//! M6c's own `level` lines, which a trace has under `@endgame`: the passtune
//! and the events of the end, and the bubbles of the Planes
//! (scripts/oracle/oraclestate.h `orc_endgame`).

use nethacked_dungeon::Bubble;
use nethacked_types::{Alignment, BranchId};
use serde_json::Value;

use super::hero_state::align_of;
use super::loader::int;
use super::state::StateLine;
use crate::mkmaze::bubbles::squares_of;
use crate::world::SimulationWorld;

/// `level endgame`: the tune, `u.uevent`, `u.udg_cnt`, `u.ublesscnt` and the
/// pets of the conduct.
/// The `u.ualignbase` it tells comes back: the loader keeps it past the
/// hero's `align`. The loader leaves `Conflict` to the hero's line and `inv_pos` to the traps.
pub(super) fn endgame_line(w: &mut SimulationWorld, line: &StateLine) -> Option<[Alignment; 2]> {
    let n = |k: &str| int(&line.fields, k);
    if let Some(tune) = line.fields.get("tune").and_then(Value::as_str) {
        w.dungeon.tune = tune.to_string();
    }
    let event = &mut w.plight.uevent;
    event.uheard_tune = n("uheard") as u8;
    event.uopened_dbridge = n("uopened") != 0;
    event.ascended = n("ascended") != 0;
    w.plight.udg_cnt = n("udg_cnt") as u32;
    w.gods.ublesscnt = n("ublesscnt") as i32;
    w.gods.ugangr = n("ugangr") as i32;
    w.conducts.pets = n("pets") as u32;
    let base = line.fields.get("alignbase").and_then(Value::as_str)?;
    let (current, original) = base.split_once(',')?;
    let base = [current, original].map(|a| align_of(a.parse().unwrap_or(0)));
    w.gods.ualignbase = base;
    Some(base)
}

/// `level begin` of a Plane or of Gehennom: the hero is there, and not on a level of the main
/// dungeon as the other levels of a trace are.
pub(super) fn on_a_plane(w: &mut SimulationWorld, begin: &StateLine) {
    let (dnum, dlevel) = (int(&begin.fields, "dnum"), int(&begin.fields, "dlevel"));
    let endgame = i64::from(w.dungeon.topology.astral_level.dnum);
    if endgame != 0 && dnum == endgame {
        w.current_branch = BranchId::ElementalPlanes;
        w.depth = dlevel as usize;
        // C: mkmaze.c fixup_special; no line of these traces tells it
        w.level.flags.hero_memory = !(w.is_waterlevel() || w.is_airlevel());
    } else if dnum == BranchId::Gehennom as i64 {
        w.current_branch = BranchId::Gehennom;
        w.depth = dlevel as usize;
    }
}

/// C's static `hero_bubble` of the last `movebubbles`: the bubble she stands in, the last of
/// them that it walked where they overlap.
// C: mkmaze.c movebubbles
pub(super) fn hero_in_bubble(w: &mut SimulationWorld) {
    if !w.is_waterlevel() {
        return;
    }
    let at = w.hero_coord();
    let holds = |b: &Bubble| squares_of(b).contains(&(at.x as i32, at.y as i32));
    let bubbles = &w.level.bubbles;
    w.water.hero_bubble = match w.water.up {
        true => bubbles.iter().rposition(holds),
        false => bubbles.iter().position(holds),
    };
}

/// `level bubbles`: `svb.bbubbles` in list order, each `[x, y, dx, dy, width,
/// height, rows]`, and which way `movebubbles` walked it last.
pub(super) fn bubbles_line(w: &mut SimulationWorld, line: &StateLine) {
    let list = line.fields.get("list").and_then(Value::as_array);
    w.water.up = int(&line.fields, "up") != 0;
    w.level.bubbles = list.expect("a list").iter().map(bubble).collect();
}

fn bubble(b: &Value) -> Bubble {
    let numbers = b.as_array().expect("a bubble").iter();
    let b: Vec<i32> = numbers
        .map(|v| v.as_i64().expect("a number") as i32)
        .collect();
    Bubble {
        x: b[0],
        y: b[1],
        dx: b[2],
        dy: b[3],
        bm: b[4..].iter().map(|v| *v as u8).collect(),
    }
}

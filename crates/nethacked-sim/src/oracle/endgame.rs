//! M6c's own `level` lines, which a trace has under `@endgame`: the passtune
//! and the events of the end, and the bubbles of the Planes
//! (scripts/oracle/oraclestate.h `orc_endgame`).

use nethacked_dungeon::Bubble;
use serde_json::Value;

use super::loader::int;
use super::state::StateLine;
use crate::world::SimulationWorld;

/// `level endgame`: the tune, `u.uevent`, `u.udg_cnt`, `u.ublesscnt` and the
/// pets of the conduct.
// not modelled: `u.ugangr` and a converted hero's `u.ualignbase` (M7). The
// loader leaves `Conflict` to the hero's line and `inv_pos` to the traps.
pub(super) fn endgame_line(w: &mut SimulationWorld, line: &StateLine) {
    let n = |k: &str| int(&line.fields, k);
    if let Some(tune) = line.fields.get("tune").and_then(Value::as_str) {
        w.dungeon.tune = tune.to_string();
    }
    let event = &mut w.plight.uevent;
    event.uheard_tune = n("uheard") as u8;
    event.uopened_dbridge = n("uopened") != 0;
    event.ascended = n("ascended") != 0;
    w.plight.udg_cnt = n("udg_cnt") as u32;
    w.divine_state.prayer_timeout = n("ublesscnt") as u32;
    w.conducts.pets = n("pets") as u32;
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

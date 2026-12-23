//! The trap and the engraving of a `sq` line: read into the level, written back as the same JSON.

use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_types::{Coord, TrapRecord, TrapType, TrapVl};
use serde_json::{json, Value};

use super::loader::Loader;
use crate::world::SimulationWorld;

fn at(v: &Value) -> Option<Coord> {
    let n = |i: usize| v.get(i).and_then(Value::as_i64);
    let (x, y) = (n(0)?, n(1)?);
    (x >= 0 && y >= 0).then(|| Coord::new_unchecked(x as usize, y as usize))
}

/// C's `union vl`, under the key the kit chose by the trap's type
/// (oraclestate.h `orc_trap_vl`).
fn vl_of(t: &Value) -> TrapVl {
    let n = |k: &str| t.get(k).and_then(Value::as_i64);
    if let Some(c) = t.get("launch2").and_then(at) {
        TrapVl::Launch2(c)
    } else if let Some(v) = n("conjoined") {
        TrapVl::Conjoined(v as u8)
    } else if let Some(v) = n("tnote") {
        TrapVl::Tnote(v as u8)
    } else {
        n("launch_otyp").map_or(TrapVl::None, |v| TrapVl::LaunchOtyp(v as i16))
    }
}

/// C `struct trap` of `trap={...}` at `c`; `None` for a type C has not.
fn trap_of(t: &Value, c: Coord) -> Option<TrapRecord> {
    let n = |k: &str| t.get(k).and_then(Value::as_i64).unwrap_or(0);
    let trap_type = TrapType::from_ttyp(i32::try_from(n("ttyp")).ok()?)?;
    let dst = (n("dnum") as i16, n("dlevel") as i16);
    Some(TrapRecord {
        tseen: n("seen") != 0,
        once: n("once") != 0,
        madeby_u: n("madeby_u") != 0,
        // maketrap leaves -1,-1 in both (trap.c)
        dst: (t.get("dnum").is_some() && dst != (-1, -1)).then_some(dst),
        launch: t.get("launch").and_then(at),
        vl: vl_of(t),
        ..TrapRecord::new(trap_type, c)
    })
}

impl Loader {
    pub(super) fn set_trap(&mut self, c: Coord, t: &Value) {
        self.world.level.traps.remove(&c);
        if t.as_object().is_none_or(|o| o.is_empty()) {
            return;
        }
        match trap_of(t, c) {
            Some(rec) => drop(self.world.level.traps.insert(c, rec)),
            None => self.skip("sq", "trap (no such trap type is placed)"),
        }
    }

    pub(super) fn set_engraving(&mut self, c: Coord, e: &Value) {
        self.world.level.engravings.remove(&c);
        if e.as_object().is_none_or(|o| o.is_empty()) {
            return;
        }
        let text = e
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let kind = e.get("type").and_then(Value::as_i64).unwrap_or(1);
        if kind == 5 {
            // C's ENGR_BLOOD: the engine has no such medium
            self.skip("sq", "engr.type (blood is held as dust)");
        }
        let medium = match kind {
            2 => EngravingMedium::Carved(0),
            3 => EngravingMedium::Burned,
            4 => EngravingMedium::Marked(0),
            6 => EngravingMedium::Headstone,
            _ => EngravingMedium::Dust(0),
        };
        self.world
            .level
            .engravings
            .insert(c, Engraving::new(text, medium));
        for k in ["guardobjects", "nowipeout", "time"] {
            self.skip("sq", &format!("engr.{k}"));
        }
    }
}

/// The trap and the engraving of a square as the `sq` line writes them.
pub(super) fn trap_json(w: &SimulationWorld, c: Coord) -> Value {
    let Some(t) = w.level.traps.get(&c) else {
        return json!({});
    };
    let (dnum, dlevel) = t.dst.unwrap_or((-1, -1));
    let launch = t.launch.map_or(json!([-1, -1]), |c| json!([c.x, c.y]));
    let mut v = json!({"ttyp": t.trap_type.ttyp(), "seen": i64::from(t.tseen),
        "once": i64::from(t.once), "madeby_u": i64::from(t.madeby_u),
        "dnum": dnum, "dlevel": dlevel, "launch": launch});
    // the union's member is the type's, as the kit writes it
    let byte = match t.vl {
        TrapVl::Conjoined(v) | TrapVl::Tnote(v) => v,
        _ => 0,
    };
    match (t.trap_type, t.vl) {
        (TrapType::RollingBoulder, TrapVl::Launch2(c)) => v["launch2"] = json!([c.x, c.y]),
        (TrapType::Pit | TrapType::SpikedPit, _) => v["conjoined"] = byte.into(),
        (TrapType::SqueakyBoard, _) => v["tnote"] = byte.into(),
        (_, TrapVl::LaunchOtyp(o)) => v["launch_otyp"] = o.into(),
        _ => {}
    }
    v
}

/// The names of the fields of a trap that differ: `trap` for its type and
/// whether it is seen, `trap.<field>` for the rest where the model has it (a
/// trace from before M6a has no `union vl`).
pub(super) fn trap_diff(got: &Value, want: &Value) -> Vec<String> {
    let of = |v: &Value, f: &str| v.get(f).cloned().unwrap_or(0.into());
    let mut out = Vec::new();
    if ["ttyp", "seen"].iter().any(|f| of(got, f) != of(want, f)) {
        out.push("trap".to_string());
    }
    let rest = [
        "once",
        "madeby_u",
        "dnum",
        "dlevel",
        "launch",
        "launch2",
        "conjoined",
        "tnote",
    ];
    let has = |k: &&str| want.get(*k).is_some();
    let otyp = Some("launch_otyp").filter(|k| has(k) || got.get(*k).is_some());
    let keys = rest.into_iter().filter(has).chain(otyp);
    out.extend(
        keys.filter(|f| of(got, f) != of(want, f))
            .map(|f| format!("trap.{f}")),
    );
    out
}

pub(super) fn engr_json(w: &SimulationWorld, c: Coord) -> Value {
    let Some(e) = w.level.engravings.get(&c) else {
        return json!({});
    };
    let ty = match e.medium {
        EngravingMedium::Dust(_) => 1,
        EngravingMedium::Carved(_) => 2,
        EngravingMedium::Burned => 3,
        EngravingMedium::Marked(_) => 4,
        EngravingMedium::Headstone => 6,
    };
    json!({"text": e.text, "type": ty})
}

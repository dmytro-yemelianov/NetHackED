//! The trap and the engraving of a `sq` line: read into the level, written back as the same JSON.

use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_types::{Coord, TrapRecord, TrapType};
use serde_json::{json, Value};

use super::loader::Loader;
use crate::world::SimulationWorld;

impl Loader {
    pub(super) fn set_trap(&mut self, c: Coord, t: &Value) {
        self.world.level.traps.remove(&c);
        let n = |k: &str| t.get(k).and_then(Value::as_i64).unwrap_or(0);
        if t.as_object().is_none_or(|o| o.is_empty()) {
            return;
        }
        let ttyp = i32::try_from(n("ttyp")).ok();
        let Some(trap_type) = ttyp.and_then(TrapType::from_ttyp) else {
            self.skip("sq", "trap (no such trap type is placed)");
            return;
        };
        let mut rec = TrapRecord::new(trap_type, c);
        rec.tseen = n("seen") != 0;
        self.world.level.traps.insert(c, rec);
        for k in ["once", "madeby_u", "dnum", "dlevel", "launch"] {
            self.skip("sq", &format!("trap.{k}"));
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
        if kind > 4 {
            // C's ENGR_BLOOD and HEADSTONE: the engine has dust, carved, burned and marked
            self.skip("sq", "engr.type (blood and headstone are held as dust)");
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
            .insert(c, Engraving { text, medium });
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
    json!({"ttyp": t.trap_type.ttyp(), "seen": t.tseen as i64})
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

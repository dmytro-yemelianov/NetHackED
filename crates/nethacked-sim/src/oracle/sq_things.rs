//! The trap and the engraving of a `sq` line: read into the level, written back as the same JSON.

use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_types::{Coord, TrapRecord, TrapState, TrapType};
use serde_json::{json, Value};

use super::loader::Loader;
use crate::world::SimulationWorld;

/// C `ttyp` and the engine's trap type (trap.h:60-81).
pub(super) const TRAPS: [(i64, TrapType); 13] = [
    (1, TrapType::Arrow),
    (2, TrapType::Dart),
    (3, TrapType::RockFall),
    (8, TrapType::SleepingGas),
    (9, TrapType::Rust),
    (10, TrapType::Fire),
    (11, TrapType::Pit),
    (12, TrapType::SpikedPit),
    (15, TrapType::Teleport),
    (16, TrapType::LevelTeleport),
    (18, TrapType::Web),
    (21, TrapType::AntiMagic),
    (22, TrapType::Polymorph),
];

impl Loader {
    pub(super) fn set_trap(&mut self, c: Coord, t: &Value) {
        self.world.level.traps.remove(&c);
        let n = |k: &str| t.get(k).and_then(Value::as_i64).unwrap_or(0);
        if t.as_object().is_none_or(|o| o.is_empty()) {
            return;
        }
        let Some((_, trap_type)) = TRAPS.iter().find(|(c, _)| *c == n("ttyp")) else {
            self.skip(
                "sq",
                "trap (a type the engine has no TrapType for is not placed)",
            );
            return;
        };
        let state = if n("seen") != 0 {
            TrapState::Revealed
        } else {
            TrapState::Hidden
        };
        let rec = TrapRecord {
            id: c.x * 100 + c.y,
            trap_type: *trap_type,
            state,
            coord: c,
        };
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
    let ttyp = TRAPS
        .iter()
        .find(|(_, tt)| *tt == t.trap_type)
        .map_or(0, |(n, _)| *n);
    json!({"ttyp": ttyp, "seen": (t.state == TrapState::Revealed) as i64})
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
    };
    json!({"text": e.text, "type": ty})
}

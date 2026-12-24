//! `monsters.json`: C's `mons[]`.

use nethacked_data::mondata::is_giant;
use nethacked_data::{MonsterDef, Prop};
use nethacked_i18n::t_monster;
use nethacked_sim::mgear::intrinsic_possible;
use nethacked_sim::SimulationWorld;
use serde_json::{json, Map, Value};

use crate::{both, rows, text, MONSTERS};

/// What a corpse gives beside the resistances of `mconveys`, as codes of
/// words `property`: C's `intrinsic_possible` from the species' flags, and the
/// strength that `corpse_intrinsic` adds for a giant.
// C: eat.c intrinsic_possible, corpse_intrinsic
fn corpse_gives(ptr: &MonsterDef) -> Vec<&'static str> {
    let flagged = [
        (Prop::Telepat, "telepat"),
        (Prop::Teleport, "teleport"),
        (Prop::TeleportControl, "teleport_control"),
    ];
    let mut codes: Vec<_> = flagged
        .into_iter()
        .filter(|(prop, _)| intrinsic_possible(*prop, ptr))
        .map(|(_, code)| code)
        .collect();
    if is_giant(ptr) {
        codes.push("strength");
    }
    codes
}

fn entry(ptr: &MonsterDef, mut row: Map<String, Value>) -> Value {
    let species = ptr.id.map(|id| id.c_name());
    assert_eq!(text(&row, "id"), species, "C's order");
    let gives = corpse_gives(ptr);
    if !gives.is_empty() {
        row.insert("corpse_gives".into(), json!(gives));
    }
    for key in ["name", "name_male", "name_female"] {
        if let Some(Value::String(name)) = row.get(key).cloned() {
            row.insert(key.into(), both(|locale| t_monster(&name, locale)));
        }
    }
    Value::Object(row)
}

/// Every species, in C's order.
pub(crate) fn entries() -> Vec<Value> {
    let world = SimulationWorld::new_with_seed(0);
    let species = world.ruleset.monsters.iter();
    species
        .zip(rows(MONSTERS, "monster"))
        .map(|(ptr, row)| entry(ptr, row))
        .collect()
}

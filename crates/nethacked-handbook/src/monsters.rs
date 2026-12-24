//! `monsters.json`: C's `mons[]`.

use nethacked_data::mondata::is_giant;
use nethacked_data::{MonsterDef, MonsterSpeciesId, Prop};
use nethacked_i18n::t_monster;
use nethacked_sim::mgear::intrinsic_possible;
use nethacked_sim::SimulationWorld;
use serde_json::{json, Map, Value};

use crate::{both, rows, text, MONSTERS};

/// The species with a teleport flag whose `cpostfx` case gives no intrinsic.
/// The engine has no port of `cpostfx` to take them from.
// C: eat.c cpostfx
const NO_INTRINSIC: [MonsterSpeciesId; 5] = [
    MonsterSpeciesId::QUANTUM_MECHANIC,
    MonsterSpeciesId::GENETIC_ENGINEER,
    MonsterSpeciesId::DEATH,
    MonsterSpeciesId::PESTILENCE,
    MonsterSpeciesId::FAMINE,
];

/// What a corpse gives beside the resistances of `mconveys`, as codes of
/// words `property`: C's `intrinsic_possible` from the species' flags, and the
/// strength that `corpse_intrinsic` adds for a giant. Nothing where C never
/// asks: `cpostfx` leaves `check_intrinsics` FALSE for the species of
/// `NO_INTRINSIC`, and a `G_NOCORPSE` species has no corpse to eat.
// C: eat.c cpostfx, intrinsic_possible, corpse_intrinsic
fn corpse_gives(ptr: &MonsterDef) -> Vec<&'static str> {
    let never = ptr.id.is_some_and(|id| NO_INTRINSIC.contains(&id));
    if never || ptr.gen_flags.iter().any(|flag| flag == "nocorpse") {
        return Vec::new();
    }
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

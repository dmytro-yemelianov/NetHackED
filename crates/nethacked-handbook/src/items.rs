//! `items.json`: C's `objects[]`, each with its full name as `obj_typename`
//! gives it for a known type.

use nethacked_data::ObjIdx;
use nethacked_i18n::objnam::{look_text_uk, obj_typename, TypeView};
use nethacked_sim::{dmgval_extra, SimulationWorld};
use nethacked_types::{ItemClass, Locale};
use serde_json::{json, Map, Value};

use crate::{both, rows, text, OBJECTS};

/// The type as a hero who knows it names it.
fn known(world: &SimulationWorld, idx: ObjIdx) -> TypeView {
    TypeView {
        name_known: true,
        uname: None,
        japanese: None,
        descr: None,
        ..world.type_view(idx)
    }
}

/// C's names of an object's two numbers, where its class gives them one.
// C: objclass.h oc_hitbon, a_ac, a_can
fn named_numbers(row: &mut Map<String, Value>) {
    let class = text(row, "class").unwrap_or_default().to_owned();
    let weapon = class == "weapon" || (class == "tool" && row.contains_key("skill"));
    let named: &[(&str, &str)] = match class.as_str() {
        "armor" => &[("ac_bonus", "oc1"), ("magic_cancellation", "oc2")],
        _ if weapon => &[("to_hit", "oc1")],
        _ => &[],
    };
    for (name, field) in named {
        let value = row[*field].clone();
        row.insert((*name).to_owned(), value);
    }
}

/// The dice `dmgval` adds to `damage_small` and `damage_large`.
// C: weapon.c dmgval
fn damage_extras(idx: ObjIdx, row: &mut Map<String, Value>) {
    let Some(kind) = idx.kind() else {
        return;
    };
    for (name, large) in [("damage_small_extra", false), ("damage_large_extra", true)] {
        let Some(extra) = dmgval_extra(kind, large) else {
            continue;
        };
        let value = match extra.n {
            0 => json!({ "plus": extra.plus }),
            n => json!({ "n": n, "d": extra.d }),
        };
        row.insert(name.to_owned(), value);
    }
}

fn entry(world: &SimulationWorld, idx: ObjIdx, mut row: Map<String, Value>) -> Value {
    let view = known(world, idx);
    let class: ItemClass = view.class;
    let name = match row.remove("name") {
        Some(_) => both(|locale| obj_typename(&view, false, locale)),
        None => Value::Null,
    };
    let appearance = match row.remove("appearance") {
        Some(Value::String(look)) => both(|locale| match locale {
            Locale::En => look.clone(),
            Locale::Uk => look_text_uk(class, &look),
        }),
        _ => Value::Null,
    };
    named_numbers(&mut row);
    damage_extras(idx, &mut row);
    row.insert("name".into(), name);
    row.insert("appearance".into(), appearance);
    Value::Object(row)
}

/// Every object type, in C's order (which is the file's).
pub(crate) fn entries() -> Vec<Value> {
    let world = SimulationWorld::new_with_seed(0);
    ObjIdx::all()
        .zip(rows(OBJECTS, "object"))
        .map(|(idx, row)| entry(&world, idx, row))
        .collect()
}

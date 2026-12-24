//! `items.json`: C's `objects[]`, each with its full name as `obj_typename`
//! gives it for a known type.

use nethacked_data::study::study_turns;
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

/// A spellbook's spell level (`oc2`) and the turns its study takes. C returns
/// before it counts them for the blank paper and the novel, and the Book of
/// the Dead has no delay.
// C: spell.c study_book
fn study(idx: ObjIdx, row: &mut Map<String, Value>) {
    use nethacked_data::ItemKindId as K;
    let unstudied = [K::SPE_BLANK_PAPER, K::SPE_NOVEL, K::SPE_BOOK_OF_THE_DEAD];
    if text(row, "class") != Some("spbook") || idx.kind().is_some_and(|k| unstudied.contains(&k)) {
        return;
    }
    let number = |key: &str| row.get(key).and_then(Value::as_u64).map(|n| n as u32);
    let (Some(level), Some(delay)) = (number("oc2"), number("delay")) else {
        return;
    };
    if let Some(turns) = study_turns(level, delay) {
        row.insert("spell_level".to_owned(), json!(level));
        row.insert("study_turns".to_owned(), json!(turns));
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
    study(idx, &mut row);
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

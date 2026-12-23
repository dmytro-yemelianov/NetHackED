//! `monsters.json`: C's `mons[]`.

use nethacked_i18n::t_monster;
use serde_json::{Map, Value};

use crate::{both, rows, MONSTERS};

fn entry(mut row: Map<String, Value>) -> Value {
    for key in ["name", "name_male", "name_female"] {
        if let Some(Value::String(name)) = row.get(key).cloned() {
            row.insert(key.into(), both(|locale| t_monster(&name, locale)));
        }
    }
    Value::Object(row)
}

/// Every species, in C's order.
pub(crate) fn entries() -> Vec<Value> {
    rows(MONSTERS, "monster").into_iter().map(entry).collect()
}

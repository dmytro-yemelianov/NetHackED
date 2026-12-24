//! `artifacts.json`: C's `artilist[]`, from the data file alone: the Rust
//! table has no attack, defence, alignment or special powers.

use nethacked_i18n::t_item;
use serde_json::{json, Map, Value};

use crate::{both, rows, text, ARTIFACTS};

/// C's `A_*` (align.h) as a code of the words.
fn alignment(value: i64) -> &'static str {
    match value {
        1 => "lawful",
        0 => "neutral",
        -1 => "chaotic",
        _ => "none",
    }
}

/// A target of a bonus, `M2_DEMON` or `S_DRAGON`, as a code of the words.
fn target(name: &str) -> Value {
    let (group, code) = match name.split_once('_') {
        Some(("S", class)) => ("monster_class", class),
        Some((_, flag)) => ("monster_flag", flag),
        None => panic!("{name}: not a target"),
    };
    json!({ "group": group, "code": code.to_lowercase() })
}

fn entry(mut row: Map<String, Value>) -> Value {
    let name = text(&row, "name").expect("a name").to_owned();
    row.insert("name".into(), both(|locale| t_item(&name, locale)));
    let align = row["alignment"].as_i64().expect("an alignment");
    row.insert("alignment".into(), alignment(align).into());
    if let Some(targets) = row.get_mut("targets") {
        let list = targets.as_array().expect("a list");
        let codes = list.iter().map(|t| target(t.as_str().expect("a name")));
        *targets = codes.collect();
    }
    Value::Object(row)
}

/// Every artifact, in C's order.
pub(crate) fn entries() -> Vec<Value> {
    rows(ARTIFACTS, "artifact").into_iter().map(entry).collect()
}

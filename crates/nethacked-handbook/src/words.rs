//! `words.json`: the label of every code the other files show.

use nethacked_i18n::{handbook, t_explain};
use serde_json::{json, Map, Value};

use crate::{both, rows, text, SCHEMA};

const MONSTER_CLASSES: &str = include_str!("../../../data/nethack-5.0/monster_classes.toml");
const OBJECT_CLASSES: &str = include_str!("../../../data/nethack-5.0/object_classes.toml");

/// The classes of a data file, by C's `explanation` of each.
fn classes(file: &str, key: &str) -> Map<String, Value> {
    let word = |row: Map<String, Value>| {
        let explanation = text(&row, "explanation").expect("an explanation");
        let id = text(&row, "id").expect("an id").to_owned();
        (id, both(|locale| t_explain(explanation, locale)))
    };
    rows(file, key).into_iter().map(word).collect()
}

pub(crate) fn file() -> String {
    let mut groups = Map::new();
    for word in handbook::words() {
        let group = groups
            .entry(word.group)
            .or_insert_with(|| Value::Object(Map::new()));
        group[word.code] = both(|locale| word.text(locale).to_owned());
    }
    let monsters = classes(MONSTER_CLASSES, "monster_class");
    groups.insert("monster_class".into(), monsters.into());
    let objects = classes(OBJECT_CLASSES, "object_class");
    groups.insert("item_class".into(), objects.into());
    let lines: Vec<String> = groups
        .into_iter()
        .map(|(name, words)| format!("{}:{words}", json!(name)))
        .collect();
    format!(
        "{{\"schema\":{SCHEMA},\"words\":{{\n{}\n}}}}\n",
        lines.join(",\n")
    )
}

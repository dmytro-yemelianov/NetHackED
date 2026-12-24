//! `words.json`: the label of every code the other files show.

use nethacked_i18n::{handbook, t_explain};
use serde_json::{json, Map, Value};

use crate::census::{trap_codes, FEATURES};
use crate::{both, rows, text, SCHEMA};

const MONSTER_CLASSES: &str = include_str!("../../../data/nethack-5.0/monster_classes.toml");
const OBJECT_CLASSES: &str = include_str!("../../../data/nethack-5.0/object_classes.toml");
/// C's `defsyms[]` (defsym.h).
pub(crate) const SYMBOLS: &str = include_str!("../../../data/nethack-5.0/map_symbols.toml");

/// The classes of a data file, by C's `explanation` of each.
fn classes(file: &str, key: &str) -> Map<String, Value> {
    let word = |row: Map<String, Value>| {
        let explanation = text(&row, "explanation").expect("an explanation");
        let id = text(&row, "id").expect("an id").to_owned();
        (id, both(|locale| t_explain(explanation, locale)))
    };
    rows(file, key).into_iter().map(word).collect()
}

/// C's `explanation` of the map symbol `S_<code>` (defsym.h).
fn symbols<'a>(codes: impl Iterator<Item = &'a str>) -> Map<String, Value> {
    let rows = rows(SYMBOLS, "map_symbol");
    let word = |code: &str| {
        let id = format!("S_{code}");
        let row = rows.iter().find(|r| text(r, "id") == Some(&id));
        let explanation = row.and_then(|r| text(r, "explanation"));
        let explanation = explanation.unwrap_or_else(|| panic!("{id}: no symbol"));
        (
            code.to_owned(),
            both(|locale| t_explain(explanation, locale)),
        )
    };
    codes.map(word).collect()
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
    let traps = trap_codes();
    let traps = symbols(traps.iter().map(|t| t.1.as_str()));
    groups.insert("trap".into(), traps.into());
    let features = symbols(FEATURES.into_iter());
    groups.insert("feature".into(), features.into());
    let lines: Vec<String> = groups
        .into_iter()
        .map(|(name, words)| format!("{}:{words}", json!(name)))
        .collect();
    format!(
        "{{\"schema\":{SCHEMA},\"words\":{{\n{}\n}}}}\n",
        lines.join(",\n")
    )
}

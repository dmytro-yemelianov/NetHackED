//! The data of the handbook (H1): the engine's tables and names as JSON.
//! Every number comes from `data/nethack-5.0` and every name from the
//! engine or `nethacked-i18n`; nothing is typed here.

mod artifacts;
mod census;
mod counts;
mod items;
mod monsters;
mod ways;
mod words;

pub use counts::counts_file;
pub use ways::ways_file;

use nethacked_types::Locale;
use serde_json::{json, Map, Value};

/// The version of the files' shape.
pub const SCHEMA: u32 = 1;

pub(crate) const OBJECTS: &str = include_str!("../../../data/nethack-5.0/objects.toml");
pub(crate) const MONSTERS: &str = include_str!("../../../data/nethack-5.0/monsters.toml");
pub(crate) const ARTIFACTS: &str = include_str!("../../../data/nethack-5.0/artifacts.toml");

/// The rows of the table `key` of a data file, each as a JSON object.
pub(crate) fn rows(text: &str, key: &str) -> Vec<Map<String, Value>> {
    let file: toml::Table = text.parse().expect("a data file");
    let rows = file[key].as_array().expect("an array of tables");
    let object = |row: &toml::Value| match serde_json::to_value(row).expect("plain data") {
        Value::Object(map) => map,
        _ => panic!("{key}: a row is not a table"),
    };
    rows.iter().map(object).collect()
}

pub(crate) fn text<'a>(row: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    row.get(key).and_then(Value::as_str)
}

/// A name in both languages.
pub(crate) fn both(name: impl Fn(Locale) -> String) -> Value {
    json!({ "en": name(Locale::En), "uk": name(Locale::Uk) })
}

/// A file of one list, an entry to a line so that a change shows as one.
pub(crate) fn list_file(key: &str, entries: &[Value]) -> String {
    let lines: Vec<String> = entries.iter().map(Value::to_string).collect();
    format!(
        "{{\"schema\":{SCHEMA},\"{key}\":[\n{}\n]}}\n",
        lines.join(",\n")
    )
}

/// The files made from the tables alone, by name.
pub fn base_files() -> Vec<(&'static str, String)> {
    vec![
        ("items.json", list_file("items", &items::entries())),
        ("monsters.json", list_file("monsters", &monsters::entries())),
        (
            "artifacts.json",
            list_file("artifacts", &artifacts::entries()),
        ),
        ("words.json", words::file()),
    ]
}

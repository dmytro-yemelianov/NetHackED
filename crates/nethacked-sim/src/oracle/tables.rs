//! The tables of O5 (`tests/oracle/sight`, `tests/oracle/names`): the level
//! block of the scenario, then groups, each with the lines that set its
//! condition and the rows C wrote for it.

use std::collections::BTreeSet;

use super::loader::Loader;
use super::state::{plane, Fields, StateLine};
use super::Trace;
use crate::world::SimulationWorld;

/// A table file: the world of its level block and its groups.
pub struct Table {
    loader: Loader,
    pub groups: Vec<TableGroup>,
}

/// `group <label> key=value...`, its state lines and its rows.
#[derive(Debug, Clone, PartialEq)]
pub struct TableGroup {
    /// The word after `group`: a number (sight) or a label (names).
    pub label: String,
    pub fields: Fields,
    /// The `sq mon mongone hero vitals` lines that set the group's condition.
    pub lines: Vec<StateLine>,
    /// The `row` lines of a sight group, the `name` lines of a names group.
    pub rows: Vec<StateLine>,
}

impl Table {
    /// The world of the level block.
    pub fn world(&self) -> &SimulationWorld {
        &self.loader.world
    }

    /// The fields the engine cannot hold, seen in the level block and the groups.
    pub fn skipped(&self) -> &BTreeSet<String> {
        &self.loader.skipped
    }

    /// A copy of the level block's world with the lines of `group` applied.
    pub fn world_for(&self, group: &TableGroup) -> SimulationWorld {
        let mut l = self.loader.clone();
        for line in &group.lines {
            l.apply(line);
        }
        l.end_group();
        l.world
    }

    /// The same, and the fields left out by the group's own lines.
    pub fn skipped_in(&self, group: &TableGroup) -> BTreeSet<String> {
        let mut l = self.loader.clone();
        group.lines.iter().for_each(|line| l.apply(line));
        l.skipped
    }
}

/// One `row` of a sight group: `couldsee`, `cansee`, `lit` and `templit`
/// planes for the squares x=0 to 79.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SightRow {
    pub y: usize,
    pub couldsee: Vec<bool>,
    pub cansee: Vec<bool>,
    pub lit: Vec<bool>,
    pub templit: Vec<bool>,
}

impl SightRow {
    /// Decodes a `row <y> couldsee= cansee= lit= templit=` line.
    pub fn parse(line: &StateLine) -> Result<Self, String> {
        let get = |k: &str| {
            let text = line
                .fields
                .get(k)
                .and_then(|v| v.as_str().map(String::from));
            let text = text.or_else(|| line.fields.get(k).map(|v| v.to_string()));
            let bits = plane(&text.ok_or(format!("row without {k}"))?, 1)?;
            Ok::<_, String>(bits.into_iter().map(|b| b != 0).collect())
        };
        Ok(Self {
            y: line.word_int(0)? as usize,
            couldsee: get("couldsee")?,
            cansee: get("cansee")?,
            lit: get("lit")?,
            templit: get("templit")?,
        })
    }
}

/// Reads `tests/oracle/sight/<name>.sight` or `tests/oracle/names/<name>.names`
/// (`sight-room`, `names`).
///
/// # Panics
///
/// Panics if there is no such table or a line does not parse.
pub fn load_table(file: &str) -> Table {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle");
    let (kind, ext) = if file.starts_with("sight") {
        ("sight", "sight")
    } else {
        ("names", "names")
    };
    let path = format!("{dir}/{kind}/{file}.{ext}");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    parse_table(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn parse_table(text: &str) -> Result<Table, String> {
    let mut loader = Loader::new(&Trace::default());
    let mut groups: Vec<TableGroup> = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let (tag, rest) = raw.split_once(' ').unwrap_or((raw, ""));
        let line = StateLine::parse(tag, rest).map_err(|e| format!("line {}: {e}", n + 1))?;
        match (tag, groups.last_mut()) {
            ("group", _) => {
                loader.end_group();
                let label = line.words.first().cloned().unwrap_or_default();
                let (fields, lines, rows) = (line.fields, Vec::new(), Vec::new());
                groups.push(TableGroup {
                    label,
                    fields,
                    lines,
                    rows,
                });
            }
            ("row" | "name", Some(g)) => g.rows.push(line),
            (_, Some(g)) => g.lines.push(line),
            (_, None) => loader.apply(&line),
        }
    }
    loader.end_group();
    Ok(Table { loader, groups })
}

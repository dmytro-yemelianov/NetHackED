//! Every killer text the sim gives as a literal has a Ukrainian name in
//! `nethacked-i18n`, so a killer added later cannot reach the tombstone in
//! English. The texts are read from the sources; the ones built around a name
//! (`format!`) are covered in the i18n crate's `killer_names` test.

use nethacked_i18n::{Locale, Messages};
use std::path::Path;

const CALLS: &[&str] = &[
    "Killer::by(\"",
    "Killer::an(\"",
    "Killer::bare(\"",
    "losexp(Some(\"",
];

/// The consts that hold a killer text.
const CONSTS: &[&str] = &[
    "MAGICAL_EXPLOSION",
    "EXPLODING_WAND_KILLER",
    "EXPLODING_RING_KILLER",
    "CHARONS_BOAT",
];

fn sources(dir: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            sources(&path, out);
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
            out.push(std::fs::read_to_string(&path).unwrap());
        }
    }
}

fn literals(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for call in CALLS {
        for part in source.split(call).skip(1) {
            found.extend(part.split('"').next().map(str::to_string));
        }
    }
    for line in source.lines() {
        let line = line.trim();
        if line.contains("const ") && CONSTS.iter().any(|c| line.contains(c)) {
            if let Some(text) = line.split('"').nth(1) {
                found.push(text.to_string());
            }
        }
    }
    found
}

#[test]
fn every_literal_killer_has_a_ukrainian_name() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut texts: Vec<String> = files.iter().flat_map(|f| literals(f)).collect();
    texts.sort();
    texts.dedup();
    assert!(texts.len() >= 20, "found only {texts:?}");
    for text in texts {
        let uk = Messages::killer_name(&text, Locale::Uk);
        assert_ne!(uk, text, "no Ukrainian name for the killer '{text}'");
    }
}

// C: trap.c:5744 help_monster_out, chest_trap
#[test]
fn a_box_and_a_monster_in_a_pit_name_their_death_in_ukrainian() {
    for text in [
        "an exploding large box",
        "trying to help a cockatrice out of a pit",
        "poisoned needle",
        "cloud of poison gas",
        "kicking a wall",
        "kicking a boulder",
        "kicking a cockatrice corpse barefoot",
        "slipped while mounting a saddled pony",
        "falling off a cockatrice",
        "riding a cockatrice",
    ] {
        let uk = Messages::killer_name(text, Locale::Uk);
        assert!(!uk.contains(|c: char| c.is_ascii_alphabetic()), "{uk}");
    }
}

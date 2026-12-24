//! The base files: as many entries as the tables, C's numbers, and the
//! committed copies current.

use serde_json::{json, Value};

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/handbook/data");

fn made(name: &str) -> (String, Value) {
    let files = nethacked_handbook::base_files();
    let (_, text) = files.into_iter().find(|f| f.0 == name).expect("a file");
    let value = serde_json::from_str(&text).expect("json");
    (text, value)
}

fn entry(list: &Value, id: &str) -> Value {
    let mut entries = list.as_array().expect("a list").iter();
    let found = entries.find(|e| e["id"] == id);
    found.unwrap_or_else(|| panic!("{id}: no entry")).clone()
}

fn assert_fields(entry: &Value, fields: Value) {
    for (key, value) in fields.as_object().expect("an object") {
        assert_eq!(&entry[key], value, "{}: {key}", entry["id"]);
    }
}

#[test]
fn the_committed_files_are_current() {
    for (name, text) in nethacked_handbook::base_files() {
        let committed = std::fs::read_to_string(format!("{DATA}/{name}")).expect(name);
        assert_eq!(committed, text, "{name}: run `nethacked-handbook base`");
    }
}

#[test]
fn every_row_of_the_tables_is_an_entry() {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/nethack-5.0");
    for (file, row, key) in [
        ("objects.toml", "[[object]]", "items"),
        ("monsters.toml", "[[monster]]", "monsters"),
        ("artifacts.toml", "[[artifact]]", "artifacts"),
    ] {
        let table = std::fs::read_to_string(format!("{data}/{file}")).expect(file);
        let rows = table.lines().filter(|l| *l == row).count();
        let (_, value) = made(&format!("{key}.json"));
        assert_eq!(value[key].as_array().map(Vec::len), Some(rows), "{key}");
    }
}

// C: objects.h long sword, leather armor, potion of healing
#[test]
fn three_items_have_cs_numbers() {
    let items = &made("items.json").1["items"];
    assert_fields(
        &entry(items, "LONG_SWORD"),
        json!({ "prob": 50, "weight": 40, "cost": 15, "damage_small": 8,
                "damage_large": 12, "to_hit": 0, "material": "iron" }),
    );
    // ARMOR stores `10 - ac` of its ac 8
    assert_fields(
        &entry(items, "LEATHER_ARMOR"),
        json!({ "prob": 75, "delay": 3, "weight": 150, "cost": 5,
                "ac_bonus": 2, "magic_cancellation": 1 }),
    );
    let healing = entry(items, "POT_HEALING");
    assert_fields(&healing, json!({ "prob": 115, "cost": 20, "weight": 20 }));
    assert_eq!(healing["name"]["en"], "potion of healing");
    assert_eq!(healing["appearance"]["en"], "purple-red");
}

// C: monsters.h giant ant, floating eye, red dragon
#[test]
fn three_monsters_have_cs_numbers() {
    let monsters = &made("monsters.json").1["monsters"];
    assert_fields(
        &entry(monsters, "GIANT_ANT"),
        json!({ "level": 2, "speed": 18, "ac": 3, "mr": 0, "difficulty": 4,
                "attacks": [{ "at": "bite", "ad": "phys", "n": 1, "d": 4 }] }),
    );
    assert_fields(
        &entry(monsters, "FLOATING_EYE"),
        json!({ "level": 2, "speed": 1, "ac": 9, "mr": 10, "difficulty": 3,
                "attacks": [{ "at": "none", "ad": "plys", "n": 0, "d": 70 }] }),
    );
    assert_fields(
        &entry(monsters, "RED_DRAGON"),
        json!({ "level": 15, "speed": 9, "ac": -1, "mr": 20, "alignment": -4,
                "weight": 4500, "nutrition": 1500, "resists": ["fire"] }),
    );
}

// C: artilist.h Excalibur, Stormbringer, Mjollnir
#[test]
fn three_artifacts_have_cs_numbers() {
    let artifacts = &made("artifacts.json").1["artifacts"];
    assert_fields(
        &entry(artifacts, "EXCALIBUR"),
        json!({ "base": "LONG_SWORD", "alignment": "lawful", "role": "KNIGHT",
                "attack": { "ad": "phys", "n": 5, "d": 10 },
                "defense": { "ad": "drli", "n": 0, "d": 0 },
                "gift_value": 10, "cost": 4000 }),
    );
    assert_fields(
        &entry(artifacts, "STORMBRINGER"),
        json!({ "alignment": "chaotic", "cost": 8000,
                "spfx": ["restr", "attk", "defn", "intel", "drli"],
                "attack": { "ad": "drli", "n": 5, "d": 2 } }),
    );
    assert_fields(
        &entry(artifacts, "MJOLLNIR"),
        json!({ "base": "WAR_HAMMER", "alignment": "neutral", "role": "VALKYRIE",
                "attack": { "ad": "elec", "n": 5, "d": 24 }, "gift_value": 8 }),
    );
}

/// The codes an entry shows, each with its group of words.
fn codes(entry: &Value) -> Vec<(&'static str, String)> {
    let fields = [
        ("material", "material"),
        ("color", "color"),
        ("flags", "object_flag"),
        ("skill", "skill"),
        ("dir", "direction"),
        ("armor_slot", "armor_slot"),
        ("property", "property"),
        ("class", "item_class"),
        ("size", "size"),
        ("sound", "sound"),
        ("flags1", "monster_flag"),
        ("flags2", "monster_flag"),
        ("flags3", "monster_flag"),
        ("gen", "generation_flag"),
        ("resists", "resistance"),
        ("conveys", "resistance"),
        ("spfx", "artifact_power"),
        ("cspfx", "artifact_power"),
        ("invoke", "invoke"),
        ("role", "role"),
        ("race", "race"),
    ];
    let mut out = Vec::new();
    for (field, group) in fields {
        let values = match &entry[field] {
            Value::Array(list) => list.clone(),
            Value::Null => Vec::new(),
            one => vec![one.clone()],
        };
        let code = |v: &Value| (group, v.as_str().expect("a code").to_owned());
        out.extend(values.iter().map(code));
    }
    for attack in entry["attacks"].as_array().into_iter().flatten() {
        out.push(("attack_type", attack["at"].as_str().expect("at").to_owned()));
        out.push(("damage_type", attack["ad"].as_str().expect("ad").to_owned()));
    }
    for key in ["attack", "defense", "carried"] {
        if let Some(ad) = entry[key]["ad"].as_str() {
            out.push(("damage_type", ad.to_owned()));
        }
    }
    out
}

#[test]
fn every_code_shown_has_its_words() {
    let words = made("words.json").1["words"].clone();
    for key in ["items", "monsters", "artifacts"] {
        for entry in made(&format!("{key}.json")).1[key]
            .as_array()
            .expect("a list")
        {
            for (mut group, code) in codes(entry) {
                if key == "monsters" && group == "item_class" {
                    group = "monster_class";
                }
                for lang in ["en", "uk"] {
                    let word = words[group][&code][lang].as_str();
                    assert!(word.is_some(), "{key}: no {lang} word {group}/{code}");
                }
            }
        }
    }
    assert_eq!(words["attack_type"]["bite"]["en"], "bite");
    assert_eq!(
        words["damage_type"]["drli"]["en"],
        "drains experience levels"
    );
    assert_eq!(words["monster_class"]["ant"]["en"], "ant or other insect");
}

// C: weapon.c dmgval
#[test]
fn a_weapons_damage_has_the_dice_that_dmgval_adds() {
    let items = &made("items.json").1["items"];
    assert_fields(
        &entry(items, "TWO_HANDED_SWORD"),
        json!({ "damage_small": 12, "damage_large": 6, "damage_small_extra": null,
                "damage_large_extra": { "n": 2, "d": 6 } }),
    );
    assert_fields(
        &entry(items, "MORNING_STAR"),
        json!({ "damage_small_extra": { "n": 1, "d": 4 },
                "damage_large_extra": { "plus": 1 } }),
    );
}

// C: artifact.c mk_artifact passes over SPFX_NOGEN, for a gift as at random.
#[test]
fn nogen_is_said_to_be_no_gift_of_the_gods() {
    let words = &made("words.json").1["words"]["artifact_power"]["nogen"];
    assert_eq!(words["en"], "never made at random nor given by the gods");
    assert_eq!(
        words["uk"],
        "не з'являється випадково і не дарується богами"
    );
}

// C: spell.c study_book, delay = -8 * oc_delay at level 7
#[test]
fn a_spellbooks_study_time_is_by_its_level() {
    let items = &made("items.json").1["items"];
    assert_fields(
        &entry(items, "SPE_FINGER_OF_DEATH"),
        json!({ "spell_level": 7, "study_turns": 80, "delay": 10 }),
    );
    for id in ["SPE_BLANK_PAPER", "SPE_NOVEL", "SPE_BOOK_OF_THE_DEAD"] {
        assert_fields(&entry(items, id), json!({ "study_turns": null }));
    }
}

// C: eat.c cpostfx, intrinsic_possible, corpse_intrinsic (conveys_STR)
#[test]
fn a_corpse_gives_more_than_its_resistances() {
    let monsters = &made("monsters.json").1["monsters"];
    for (id, gives) in [
        ("FLOATING_EYE", json!(["telepat"])),
        ("MASTER_MIND_FLAYER", json!(["telepat"])),
        ("TENGU", json!(["teleport", "teleport_control"])),
        ("STONE_GIANT", json!(["strength"])),
        ("GIANT_ANT", Value::Null),
        // cpostfx leaves check_intrinsics FALSE
        ("QUANTUM_MECHANIC", Value::Null),
        ("GENETIC_ENGINEER", Value::Null),
        ("DEATH", Value::Null),
        ("PESTILENCE", Value::Null),
        ("FAMINE", Value::Null),
        // G_NOCORPSE
        ("GIANT_ZOMBIE", Value::Null),
        ("GIANT_MUMMY", Value::Null),
    ] {
        assert_eq!(entry(monsters, id)["corpse_gives"], gives, "{id}");
    }
}

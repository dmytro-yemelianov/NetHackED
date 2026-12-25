//! The spell calculator at its public functions. The numbers are worked by hand from
//! spell.c percent_success.

use super::*;
use serde_json::{json, Value};

fn ask(change: Value) -> Vec<Value> {
    let mut q = json!({
        "role": "WIZARD", "level": 1, "int": 18, "wis": 10, "skill": "basic",
    });
    for (k, v) in change.as_object().expect("an object") {
        q[k] = v.clone();
    }
    let said = answer(&q.to_string()).expect("answered");
    let said: Value = serde_json::from_str(&said).expect("JSON");
    said["spells"].as_array().expect("spells").clone()
}

fn failure(change: Value, item: &str) -> i64 {
    let spells = ask(change);
    let line = spells.iter().find(|s| s["item"] == item).expect(item);
    line["failure"].as_i64().expect("a number")
}

#[test]
fn every_spell_is_listed_with_its_level_and_no_blank_book() {
    let spells = ask(json!({}));
    let bolt = spells.iter().find(|s| s["item"] == "SPE_FORCE_BOLT");
    assert_eq!(bolt.expect("force bolt")["level"], 1);
    for none in ["SPE_BLANK_PAPER", "SPE_NOVEL", "SPE_BOOK_OF_THE_DEAD"] {
        assert!(spells.iter().all(|s| s["item"] != none), "{none}");
    }
}

// Wizard, level 1, Int 18, basic, level 1: chance = 99 then +min(15*5/1, 20) = 119;
// splcaster 1: 119 * 19 / 15 - 1 = 149 -> 100, so no failure.
// In plate mail: splcaster 11: 119 * 9 / 15 - 11 = 60.
#[test]
fn armour_is_counted_as_the_engine_counts_it() {
    assert_eq!(failure(json!({}), "SPE_FORCE_BOLT"), 0);
    assert_eq!(
        failure(json!({ "suit": "PLATE_MAIL" }), "SPE_FORCE_BOLT"),
        40
    );
    // a heavy shield quarters the chance: 119 / 4 = 29; splcaster 4: 29 * 16 / 15 - 4 = 26
    assert_eq!(
        failure(json!({ "shield": "LARGE_SHIELD" }), "SPE_FORCE_BOLT"),
        74
    );
    // a small one does not: 119 * 16 / 15 - 4 = 122 -> 100
    assert_eq!(
        failure(json!({ "shield": "SMALL_SHIELD" }), "SPE_FORCE_BOLT"),
        0
    );
}

#[test]
fn every_role_code_of_the_handbook_is_known() {
    for role in [
        "ARCHEOLOGIST",
        "BARBARIAN",
        "CAVE_DWELLER",
        "CLERIC",
        "HEALER",
        "KNIGHT",
        "MONK",
        "RANGER",
        "ROGUE",
        "SAMURAI",
        "TOURIST",
        "VALKYRIE",
        "WIZARD",
    ] {
        ask(json!({ "role": role }));
    }
    assert!(answer(r#"{"role":"BARD","level":1,"int":10,"wis":10,"skill":"basic"}"#).is_err());
}

// A Priest is a Wisdom caster, and C gives no other role her numbers.
#[test]
fn the_role_names_its_statistic() {
    let at = |wis| failure(json!({ "role": "CLERIC", "wis": wis }), "SPE_FORCE_BOLT");
    assert!(at(8) > at(18));
}

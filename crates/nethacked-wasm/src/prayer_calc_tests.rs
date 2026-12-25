//! The prayer calculator at its public functions. What is asserted is worked from pray.c
//! can_pray, prayer_done, pleased and angrygods.

use super::*;
use serde_json::{json, Value};

fn ask(change: Value) -> Value {
    let mut q = json!({
        "alignment": "neutral", "altar": "none", "record": 10, "luck": 0, "anger": 0,
        "timeout": 0, "trouble": "none",
    });
    for (k, v) in change.as_object().expect("an object") {
        q[k] = v.clone();
    }
    serde_json::from_str(&answer(&q.to_string()).expect("answered")).expect("JSON")
}

fn verdict(change: Value) -> String {
    ask(change)["verdict"].as_str().expect("a verdict").into()
}

#[test]
fn the_conditions_settle_what_the_prayer_meets() {
    assert_eq!(verdict(json!({})), "pleased");
    assert_eq!(ask(json!({}))["safe"], true);
    assert_eq!(verdict(json!({ "timeout": 1 })), "too_soon");
    // big trouble is heard 200 turns early
    assert_eq!(
        verdict(json!({ "timeout": 200, "trouble": "major" })),
        "pleased"
    );
    assert_eq!(
        verdict(json!({ "timeout": 201, "trouble": "major" })),
        "too_soon"
    );
    assert_eq!(
        verdict(json!({ "timeout": 101, "trouble": "minor" })),
        "too_soon"
    );
    for naughty in [
        json!({ "luck": -1 }),
        json!({ "anger": 1 }),
        json!({ "record": -1 }),
    ] {
        assert_eq!(verdict(naughty), "angry");
    }
    assert_eq!(verdict(json!({ "altar": "lawful" })), "not_your_god");
    assert_eq!(verdict(json!({ "altar": "unaligned" })), "moloch");
    assert_eq!(verdict(json!({ "gehennom": true })), "gehennom");
    assert_eq!(ask(json!({ "gehennom": true }))["safe"], false);
}

#[test]
fn water_on_the_altar() {
    let own = ask(json!({ "altar": "neutral", "water": true }));
    assert_eq!(own["water"], true);
    let abroad = ask(json!({ "altar": "lawful", "water": true }));
    assert_eq!(
        (&abroad["verdict"], &abroad["water"]),
        (&json!("water_abroad"), &json!(false))
    );
}

// Off an altar, luck 0: rn1(2, 1) is 1 or 2, so no favor follows, and a god in a good
// mood mends the worst trouble or all major ones.
#[test]
fn the_draws_are_counted() {
    let said = ask(json!({ "trouble": "major", "record": 14 }));
    assert_eq!(
        said["mend"],
        json!({ "of": 2, "outcomes": [["worst", 1], ["major", 1]] })
    );
    assert_eq!(said["favor"], Value::Null);
    // in a temple of her own with luck 3, rn1(7, 1): 5, 6 and 7 bring a favor
    let temple = ask(json!({ "altar": "neutral", "temple": true, "luck": 3 }));
    assert_eq!(temple["favor_share"], json!([3, 7]));
    assert_eq!(temple["favor"]["of"], 4);
    assert_eq!(temple["mend"], Value::Null);
    // devout and untroubled: a favor and nothing else
    assert_eq!(ask(json!({ "record": 14 }))["favor_share"], json!([1, 1]));
}

// maxanger of her own god: 3 * ugangr - luck / 3, at least 1.
#[test]
fn an_angry_god_lists_what_may_happen() {
    let calm = ask(json!({ "record": -1 }));
    assert_eq!(
        calm["wrath"],
        json!({ "of": 1, "outcomes": [["displeased", 1]] })
    );
    let angry = ask(json!({ "anger": 3 }));
    assert_eq!(angry["wrath"]["of"], 9);
    let below = ask(json!({ "gehennom": true }));
    assert_eq!(below["wrath_may_spare"], true);
}

// Who is not strident gets what Luck decides at record 0, and one thing above it.
#[test]
fn low_standing_leaves_a_draw_that_luck_bends() {
    let doubt = ask(json!({ "trouble": "major", "record": 0 }));
    assert_eq!(doubt["mend"]["of"], 0);
    assert_eq!(
        doubt["mend"]["outcomes"],
        json!([["nothing", 0], ["worst", 0]])
    );
    let sure = ask(json!({ "trouble": "major", "record": 1 }));
    assert_eq!(sure["mend"]["outcomes"], json!([["worst", 2]]));
}

#[test]
fn what_cannot_be_is_refused() {
    let q = r#"{"alignment":"none","altar":"none","record":0,"luck":0,"anger":0,"timeout":0,"trouble":"none"}"#;
    assert!(answer(q).is_err());
    assert!(limits().contains("luck"));
}

// Too soon costs 3 of u.uluck, not of the luckstone's part (pray.c prayer_done): from
// -11, Luck ends at -13, and angrygods draws over min(3 - Luck, 15), strident 3 - Luck / 3.
#[test]
fn a_luckstones_part_outlasts_the_clamp() {
    let wrath = |change: Value| ask(change)["wrath"]["of"].clone();
    assert_eq!(wrath(json!({ "luck": -11, "timeout": 1, "record": 0 })), 15);
    assert_eq!(wrath(json!({ "luck": -11, "timeout": 1, "record": 10 })), 7);
}

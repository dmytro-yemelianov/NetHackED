//! `ways.json`: C's depths and level files, codes that have entries and words,
//! and a committed file that a short run does not contradict.

use serde_json::{json, Value};

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/handbook/data");

fn committed(name: &str) -> Value {
    let text = std::fs::read_to_string(format!("{DATA}/{name}")).expect(name);
    serde_json::from_str(&text).expect("json")
}

fn list(value: &Value) -> &Vec<Value> {
    value.as_array().expect("a list")
}

fn level(ways: &Value, name: &str) -> Value {
    let found = list(&ways["levels"]).iter().find(|l| l["level"] == name);
    found.expect(name).clone()
}

fn depths(entry: &Value) -> Vec<i64> {
    let depth = |d: &Value| d["depth"].as_i64().expect("a depth");
    list(&entry["depths"]).iter().map(depth).collect()
}

fn count(file: &Value, kind: &str, id: &str) -> u64 {
    let found = list(&file[kind]).iter().find(|e| e["id"] == id);
    found.map_or(0, |e| e["count"].as_u64().expect("a count"))
}

// C: dungeon.lua oracle (base 5, range 5); oracle.lua's statues, fountains, Oracle
#[test]
fn the_oracle_is_cs() {
    let oracle = level(&committed("ways.json"), "oracle");
    assert!(depths(&oracle).iter().all(|d| (5..=9).contains(d)));
    let file = &oracle["files"][0];
    assert_eq!(file["file"], "oracle.lua");
    assert_eq!(count(file, "items", "STATUE"), 8);
    assert_eq!(count(file, "features", "fountain"), 4);
    assert_eq!(count(file, "monsters", "ORACLE"), 1);
}

// C: dungeon.lua sanctum; sanctum.lua's altar and its three named devils
#[test]
fn the_sanctum_is_cs() {
    let sanctum = level(&committed("ways.json"), "sanctum");
    let file = &sanctum["files"][0];
    assert_eq!(count(file, "features", "altar"), 1);
    for devil in ["HORNED_DEVIL", "BARBED_DEVIL", "ERINYS"] {
        assert!(count(file, "monsters", devil) >= 1, "{devil}");
    }
}

// C: dungeon.lua the Mines' branch (base 2, range 3), and minetn's seven files
#[test]
fn the_mines_are_cs() {
    let ways = committed("ways.json");
    let branches = list(&ways["branches"]);
    let mines = branches.iter().find(|b| b["to"] == "The Gnomish Mines");
    assert_eq!(depths(mines.expect("the mines")), [2, 3, 4]);
    let town = level(&ways, "minetn");
    assert_eq!(list(&town["files"]).len(), 7);
    assert_eq!(ways["seeds"], json!({ "first": 1, "count": 200 }));
}

// C: role.c role_init's nemesis; makemon.c makemon, MS_NEMESIS
#[test]
fn every_goal_of_the_quest_has_the_bell() {
    let goal = level(&committed("ways.json"), "x-goal");
    let files = list(&goal["files"]);
    assert_eq!(files.len(), 13);
    for file in files {
        let bells = count(file, "items", "BELL_OF_OPENING");
        assert_eq!(bells, 1, "{}", file["file"]);
    }
}

#[test]
fn every_code_of_ways_has_its_entry_and_words() {
    let ways = committed("ways.json");
    let words = committed("words.json")["words"].clone();
    let known = |file: &str, key: &str, id: &Value| {
        list(&committed(file)[key]).iter().any(|e| e["id"] == *id)
    };
    for level in list(&ways["levels"]) {
        let (name, dungeon) = (level["level"].as_str(), level["dungeon"].as_str());
        assert!(
            words["level"][name.expect("a level")].is_object(),
            "{name:?}"
        );
        assert!(words["dungeon"][dungeon.expect("a dungeon")].is_object());
        for file in list(&level["files"]) {
            if let Some(role) = file["role"].as_str() {
                assert!(words["role"][role].is_object(), "role {role}");
            }
            for (kind, key) in [("monsters", "monsters"), ("items", "items")] {
                for seen in list(&file[kind]) {
                    let json = format!("{key}.json");
                    assert!(known(&json, key, &seen["id"]), "{}", seen["id"]);
                }
            }
            for seen in list(&file["artifacts"]) {
                assert!(known("artifacts.json", "artifacts", &seen["id"]), "{seen}");
            }
            for (kind, group) in [("features", "feature"), ("traps", "trap")] {
                for seen in list(&file[kind]) {
                    let code = seen["id"].as_str().expect("a code");
                    assert!(words[group][code]["uk"].is_string(), "{group} {code}");
                }
            }
        }
    }
}

/// The seeds 1 to 2 are among the committed file's: a thing under every one of
/// its seeds is under those two, and their depths are among its depths.
#[test]
fn a_short_run_agrees_with_the_committed_file() {
    let ways = committed("ways.json");
    let short: Value = serde_json::from_str(&nethacked_handbook::ways_file(1, 2)).expect("json");
    for few in list(&short["levels"]) {
        let name = few["level"].as_str().expect("a level");
        let many = level(&ways, name);
        assert!(
            depths(few).iter().all(|d| depths(&many).contains(d)),
            "{name}"
        );
        for file in list(&few["files"]) {
            let same = |f: &&Value| f["file"] == file["file"];
            let kept = list(&many["files"]).iter().find(same).expect("the file");
            for kind in ["monsters", "items", "artifacts", "features", "traps"] {
                for seen in list(&kept[kind]) {
                    let id = seen["id"].as_str().expect("an id");
                    let least = seen["count"].as_u64().expect("a count");
                    assert!(
                        count(file, kind, id) >= least,
                        "{}: {kind} {id}",
                        file["file"]
                    );
                }
            }
        }
    }
}

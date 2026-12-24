//! `counts.json`: a small run against itself and the committed file.

use std::collections::BTreeSet;

use nethacked_handbook::counts_file;
use serde_json::Value;

const KINDS: [&str; 3] = ["monsters", "items", "artifacts"];

/// Levels at each depth of the small run.
const FEW: u32 = 12;

fn parse(text: &str) -> Value {
    serde_json::from_str(text).expect("counts.json")
}

fn committed() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/handbook/data");
    let text = std::fs::read_to_string(format!("{path}/counts.json"));
    parse(&text.expect("committed counts.json"))
}

fn id<'a>(file: &'a Value, kind: &str, at: &Value) -> &'a str {
    let at = at.as_u64().expect("a place in ids") as usize;
    file["ids"][kind][at].as_str().expect("an id")
}

/// The ids a depth of `file` lists for `kind`, rated or rare.
fn listed<'a>(file: &'a Value, depth: &Value, kind: &str) -> BTreeSet<&'a str> {
    let rates = depth[kind]["rates"].as_array().expect("rates");
    let rare = depth[kind]["rare"].as_array().expect("rare");
    let ats = rates.iter().map(|r| &r[0]).chain(rare);
    ats.map(|at| id(file, kind, at)).collect()
}

fn depths(file: &Value) -> &Vec<Value> {
    file["depths"].as_array().expect("depths")
}

#[test]
fn a_small_run_is_the_same_each_time_and_is_part_of_the_committed_one() {
    let text = counts_file(1, FEW);
    assert_eq!(text, counts_file(1, FEW), "the same seed, the same file");
    let (small, all) = (parse(&text), committed());
    assert_eq!(small["levels"], FEW);
    assert_eq!(all["seeds"]["first"], 1);
    assert_eq!(all["levels"], 1000);
    for key in ["role", "branch", "rare_below"] {
        assert_eq!(small[key], all[key], "{key}");
    }
    // the small run's levels are the first of the committed run's
    for few in depths(&small) {
        let many = depths(&all).iter().find(|d| d["depth"] == few["depth"]);
        let many = many.expect("the depth is committed");
        for kind in KINDS {
            let (few, many) = (listed(&small, few, kind), listed(&all, many, kind));
            assert!(few.is_subset(&many), "{kind}: the file is out of date");
        }
    }
}

#[test]
fn a_thing_on_few_levels_is_rare_and_a_rate_has_its_margin() {
    let file = committed();
    let below = file["rare_below"].as_f64().expect("rare_below");
    let z = 1.96_f64;
    for depth in depths(&file) {
        let level = depth["depth"].as_u64().expect("depth");
        assert_eq!(depth["hero_level"], level.min(30));
        let n = depth["levels"].as_f64().expect("levels");
        assert_eq!(depth["levels"], file["levels"]);
        for kind in KINDS {
            for row in depth[kind]["rates"].as_array().expect("rates") {
                let p = row[1].as_f64().expect("rate");
                assert!(p >= below / n && p <= 1.0, "{kind} {row}");
                let spread = (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt();
                let margin = z * spread / (1.0 + z * z / n);
                let given = row[2].as_f64().expect("margin");
                assert!((given - margin).abs() < 1e-4, "{kind} {row}");
            }
        }
    }
}

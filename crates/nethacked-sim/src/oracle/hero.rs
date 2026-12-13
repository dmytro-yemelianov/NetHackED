//! `hero` and `vitals` lines: the hero's numbers, pack and track, and the
//! counts of births and deaths of each species.

use nethacked_arena::ItemLocation;
use nethacked_data::MonsterSpeciesId;
use nethacked_types::Coord;
use serde_json::{json, Value};

use super::loader::{int, merge, Loader};
use super::objects::{chain_fields, compare_chain, spawn_chain};
use super::state::{Fields, StateLine};
use crate::progress::A_STR;
use crate::world::SimulationWorld;

type Get = fn(&SimulationWorld) -> i64;
type Set = fn(&mut SimulationWorld, i64);

/// The numbers of the `hero` line that the engine holds: (name, get, set).
const NUMS: [(&str, Get, Set); 14] = [
    (
        "x",
        |w| w.hero_coord().x as i64,
        |w, v| set_xy(w, Some(v), None),
    ),
    (
        "y",
        |w| w.hero_coord().y as i64,
        |w, v| set_xy(w, None, Some(v)),
    ),
    (
        "hp",
        |w| w.arena.actors[w.player_id].hp as i64,
        |w, v| w.arena.actors[w.player_id].hp = v as u32,
    ),
    (
        "hpmax",
        |w| w.arena.actors[w.player_id].max_hp as i64,
        |w, v| w.arena.actors[w.player_id].max_hp = v as u32,
    ),
    (
        "ulevel",
        |w| w.arena.actors[w.player_id].level as i64,
        |w, v| w.arena.actors[w.player_id].level = v as u32,
    ),
    (
        "str",
        |w| w.progress.attr_base[A_STR] as i64,
        |w, v| w.progress.attr_base[A_STR] = v as i32,
    ),
    (
        "luck",
        |w| w.player_luck as i64,
        |w, v| w.player_luck = v as i32,
    ),
    (
        "alignrecord",
        |w| w.alignment_record as i64,
        |w, v| w.alignment_record = v as i32,
    ),
    (
        "moves",
        |w| w.scheduler.turn as i64,
        |w, v| w.scheduler.turn = v as u64,
    ),
    ("ident", |w| w.ident as i64, |w, v| w.ident = v as u32),
    (
        "umovement",
        |w| w.arena.actors[w.player_id].movement as i64,
        |w, v| w.arena.actors[w.player_id].movement = v.max(0) as u32,
    ),
    (
        "uhunger",
        |w| w.player_nutrition as i64,
        |w, v| w.player_nutrition = v as i32,
    ),
    (
        "gold",
        |w| w.player_gold as i64,
        |w, v| w.player_gold = v as u32,
    ),
    (
        "uexp",
        |w| w.progress.exp as i64,
        |w, v| w.progress.exp = v as u64,
    ),
];

const NUMS2: [(&str, Get, Set); 2] = [
    ("uen", |w| w.player_pw as i64, |w, v| w.player_pw = v as u32),
    (
        "uenmax",
        |w| w.player_max_pw as i64,
        |w, v| w.player_max_pw = v as u32,
    ),
];

/// Fields of the `hero` line the engine cannot hold yet: neither applied nor compared.
pub const SKIPPED_HERO_FIELDS: [&str; 30] = [
    "dnum",
    "dlevel",
    "uluck",
    "moreluck",
    "align",
    "alignabuse",
    "uhave",
    "utrap",
    "utraptype",
    "uswallow",
    "ustuck",
    "usteed",
    "uundetected",
    "uinvulnerable",
    "umonnum",
    "umonster",
    "ac",
    "nv_range",
    "xray_range",
    "uhs",
    "role",
    "race",
    "ux0",
    "uy0",
    "uz0",
    "uinwater",
    "ulycn",
    "mfemale",
    "usleep",
    "props",
];

/// More of them: C's flags that are not the hero's.
const SKIPPED_HERO_FLAGS: [&str; 6] = [
    "qexpelled",
    "udemigod",
    "invoked",
    "verbose",
    "in_mklev",
    "no_of_wizards",
];

fn set_xy(w: &mut SimulationWorld, x: Option<i64>, y: Option<i64>) {
    let p = &mut w.arena.actors[w.player_id].coord;
    *p = Coord::new_unchecked(x.map_or(p.x, |v| v as usize), y.map_or(p.y, |v| v as usize));
}

fn all_nums() -> impl Iterator<Item = &'static (&'static str, Get, Set)> {
    NUMS.iter().chain(NUMS2.iter())
}

fn is_known(key: &str) -> bool {
    all_nums().any(|n| n.0 == key)
        || SKIPPED_HERO_FIELDS.contains(&key)
        || SKIPPED_HERO_FLAGS.contains(&key)
        || ["debug_mongen", "track", "pack"].contains(&key)
}

impl Loader {
    /// A `hero` line.
    pub(super) fn hero_line(&mut self, line: &StateLine) {
        for key in line.fields.keys() {
            assert!(is_known(key), "unknown hero field {key}");
        }
        merge(&mut self.hero, &line.fields);
        for (name, _, set) in all_nums() {
            if let Some(v) = line.fields.get(*name).and_then(Value::as_i64) {
                set(&mut self.world, v);
            }
        }
        for key in line.fields.keys() {
            let flag = SKIPPED_HERO_FLAGS.contains(&key.as_str()) || key == "debug_mongen";
            if flag || SKIPPED_HERO_FIELDS.contains(&key.as_str()) {
                self.skip("hero", key);
            }
        }
        if let Some(list) = line.fields.get("pack").and_then(Value::as_array) {
            let pid = self.world.player_id;
            for old in self.world.arena.items_carried_by(pid) {
                self.destroy_with_contents(old);
            }
            let place = ItemLocation::CarriedBy(pid);
            spawn_chain(&mut self.world, list, &place, &mut self.skipped);
        }
        if let Some(t) = line.fields.get("track") {
            set_track(&mut self.world, t);
        }
    }

    /// A `vitals <species> born= died= flags=` line.
    pub(super) fn vitals_line(&mut self, line: &StateLine) {
        let m = MonsterSpeciesId(line.word_int(0).unwrap_or_else(|e| panic!("vitals: {e}")) as u16);
        for key in line.fields.keys() {
            assert!(
                ["born", "died", "flags"].contains(&key.as_str()),
                "unknown vitals field {key}"
            );
        }
        let (born, died) = (
            int(&line.fields, "born") as u8,
            int(&line.fields, "died") as u8,
        );
        self.world.births.insert(m, born);
        self.world.ending.died.insert(m, died);
        self.skip("vitals", "flags");
    }
}

/// `track={cnt,pnt,sq}`: the hero's track on the level, oldest first.
fn set_track(w: &mut SimulationWorld, t: &Value) {
    let n = |k: &str| t.get(k).and_then(Value::as_u64).unwrap_or(0) as usize;
    let (cnt, pnt) = (n("cnt"), n("pnt"));
    let sq = t
        .get("sq")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut ring = vec![Coord::new_unchecked(0, 0); cnt];
    for (i, p) in sq.iter().enumerate().take(cnt) {
        let at = |j: usize| p.get(j).and_then(Value::as_u64).unwrap_or(0) as usize;
        let slot = (pnt + 100 * 2 - cnt + i) % 100;
        ring[slot.min(cnt.saturating_sub(1))] = Coord::new_unchecked(at(0), at(1));
    }
    w.level.utrack = nethacked_dungeon::level::Utrack { ring, pnt };
}

/// The hero as a `hero` line writes the fields the engine holds.
pub fn hero_fields(w: &SimulationWorld) -> Fields {
    let mut f = Fields::new();
    for (name, get, _) in all_nums() {
        f.insert((*name).into(), get(w).into());
    }
    let pack = chain_fields(w, &ItemLocation::CarriedBy(w.player_id));
    f.insert("pack".into(), pack.into());
    let u = &w.level.utrack;
    let sq: Vec<Value> = (0..u.ring.len())
        .map(|i| {
            let c = u.ring[(u.pnt + 100 * 2 - u.ring.len() + i) % 100 % u.ring.len().max(1)];
            json!([c.x, c.y])
        })
        .collect();
    f.insert(
        "track".into(),
        json!({"cnt": u.ring.len(), "pnt": u.pnt, "sq": sq}),
    );
    f
}

/// The names of the fields of the hero's line that differ (the pack as
/// `pack[n].field`).
pub(super) fn compare_hero(got: &Fields, want: &Fields) -> Vec<String> {
    let mut out = Vec::new();
    for (name, _, _) in all_nums() {
        let key = (*name).to_string();
        if int(got, name) != int(want, name) {
            out.push(key);
        }
    }
    if got.get("track") != want.get("track") && want.contains_key("track") {
        out.push("track".into());
    }
    let list = |f: &Fields| {
        f.get("pack")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    if want.contains_key("pack") {
        out.extend(compare_chain(&list(got), &list(want), "pack"));
    }
    out
}

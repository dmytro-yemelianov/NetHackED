//! The fields of the `hero` line of M7a's state: the spells, the skills, the
//! form and what prayer and magic read (scripts/oracle/oraclestate.h
//! `orc_hero_magic`, `@magic`). A trace without them is read as before.

use nethacked_types::{Skill, SkillLevel};
use serde_json::{json, Value};

use super::objects::kind_of;
use super::state::Fields;
use crate::helpless::AfterNmv;
use crate::hunger::C_UHS;
use crate::progress::A_STR;
use crate::spell::Spell;
use crate::world::SimulationWorld;

type Get = fn(&SimulationWorld) -> i64;
type Set = fn(&mut SimulationWorld, i64);

/// `u.mh` and `u.mhmax`: the player's actor has them while she is changed.
fn form_hp(w: &SimulationWorld) -> (i64, i64) {
    let you = &w.arena.actors[w.player_id];
    match w.hero.upolyd() {
        true => (you.hp.into(), you.max_hp.into()),
        false => (w.hero.mh.into(), w.hero.mhmax.into()),
    }
}

/// The numbers among them, and those of `struct you` that X1 gave a field.
pub(super) const NUMS4: [(&str, Get, Set); 14] = [
    ("mh", |w| form_hp(w).0, |w, v| w.hero.mh = v as i32),
    ("mhmax", |w| form_hp(w).1, |w, v| w.hero.mhmax = v as i32),
    (
        "mtimedone",
        |w| w.hero.mtimedone.into(),
        |w, v| w.hero.mtimedone = v as i32,
    ),
    (
        "ulevelmax",
        |w| w.progress.level_max.into(),
        |w, v| w.progress.level_max = v as u32,
    ),
    (
        "uspellprot",
        |w| w.progress.uspellprot.into(),
        |w, v| w.progress.uspellprot = v as u32,
    ),
    (
        "usptime",
        |w| w.spells.usptime.into(),
        |w, v| w.spells.usptime = v as u8,
    ),
    (
        "uspmtime",
        |w| w.spells.uspmtime.into(),
        |w, v| w.spells.uspmtime = v as u8,
    ),
    (
        "ugifts",
        |w| w.gods.ugifts.into(),
        |w, v| w.gods.ugifts = v as i32,
    ),
    (
        "lastinvnr",
        |w| w.lastinvnr.into(),
        |w, v| w.lastinvnr = v as u8,
    ),
    // u.ulycn: a monster number, NON_PM (-1) for none
    (
        "ulycn",
        |w| w.plight.ulycn.map_or(-1, |m| m as i64),
        |w, v| w.plight.ulycn = usize::try_from(v).ok(),
    ),
    (
        "mfemale",
        |w| w.hero.mfemale.into(),
        |w, v| w.hero.mfemale = v != 0,
    ),
    (
        "alignabuse",
        |w| w.gods.ualign_abuse.into(),
        |w, v| w.gods.ualign_abuse = v as u32,
    ),
    (
        "uinvulnerable",
        |w| w.gods.uinvulnerable.into(),
        |w, v| w.gods.uinvulnerable = v != 0,
    ),
    (
        "umconf",
        |w| w.hero.umconf.into(),
        |w, v| w.hero.umconf = v as u32,
    ),
];

/// `u.uhp` and `u.mh`: the player's actor has those of the form she is in.
/// Her speed is the form's.
pub(super) fn apply_hit_points(w: &mut SimulationWorld, f: &Fields) {
    if let Some(speed) = w.youmonst_data().map(|d| d.speed) {
        w.scheduler.hero_speed = speed;
    }
    let h = &w.hero;
    let (hp, max) = match h.upolyd() && f.contains_key("mh") {
        true => (h.mh, h.mhmax),
        false => (h.base_hp, h.base_max_hp),
    };
    if f.contains_key("hp") {
        let you = &mut w.arena.actors[w.player_id];
        (you.hp, you.max_hp) = (hp.max(0) as u32, max.max(0) as u32);
    }
}

/// The keys that are lists.
pub(super) const LISTS: [&str; 8] = [
    "spells",
    "skills",
    "macurr",
    "mamax",
    "amax",
    "uhpinc",
    "ueninc",
    "weaponslots",
];

/// `skillsadvanced`, a count: C writes no `u.skill_record`.
pub(super) const ADVANCED: &str = "skillsadvanced";

fn ints(v: &Value) -> Vec<i64> {
    let list = v.as_array().map(Vec::as_slice).unwrap_or_default();
    list.iter().filter_map(Value::as_i64).collect()
}

fn six(place: &mut [i32; 6], v: &Value) {
    for (p, v) in place.iter_mut().zip(ints(v)) {
        *p = v as i32;
    }
}

/// `u.uhs`, and what goes with it: the lines record no `u.atemp`, and C's
/// ATEMP(A_STR) is -1 while she is WEAK or worse (eat.c newuhs). `str` was
/// read with it.
pub(super) fn apply_uhs(w: &mut SimulationWorld, v: Option<i64>) {
    let Some(v) = v else { return };
    w.uhs = C_UHS[v as usize];
    let weak = i32::from(w.hero_is_weak());
    w.progress.attr_base[A_STR] += weak + w.progress.atemp[A_STR];
    w.progress.atemp[A_STR] = -weak;
    if w.fainted() {
        w.moveloop.afternmv = Some(AfterNmv::Unfaint);
    }
}

/// Applies the lists a `hero` line has; the names of those it could not come
/// back.
pub(super) fn apply(w: &mut SimulationWorld, f: &Fields) -> Vec<String> {
    let mut left = Vec::new();
    if let Some(v) = f.get("spells") {
        apply_spells(w, v);
    }
    if let Some(v) = f.get("skills") {
        apply_skills(w, v);
    }
    if let Some(v) = f.get("weaponslots").and_then(Value::as_i64) {
        w.hero.skills.available_slots = v as u8;
    }
    if let Some(n) = f.get(ADVANCED).and_then(Value::as_i64) {
        w.hero.skills.record.truncate(n as usize);
        if w.hero.skills.record.len() != n as usize {
            left.push("skillsadvanced (the line has no u.skill_record)".to_string());
        }
    }
    for (key, place) in [("macurr", &mut w.hero.macurr), ("mamax", &mut w.hero.mamax)] {
        if let Some(v) = f.get(key) {
            six(place, v);
        }
    }
    if let Some(v) = f.get("amax") {
        six(&mut w.progress.attr_max, v);
    }
    let lists = [
        ("uhpinc", &mut w.progress.hp_increments),
        ("ueninc", &mut w.progress.en_increments),
    ];
    for (key, place) in lists {
        if let Some(v) = f.get(key) {
            *place = ints(v).into_iter().map(|v| v as i32).collect();
        }
    }
    left
}

/// `spells=[[otyp,level,memory]...]`, in the order of the letters.
fn apply_spells(w: &mut SimulationWorld, list: &Value) {
    let rows = list.as_array().map(Vec::as_slice).unwrap_or_default();
    w.spells.spl_book = (rows.iter().map(ints))
        .map(|r| Spell {
            sp_id: kind_of(r[0]),
            sp_lev: r[1] as u32,
            sp_know: r[2] as i32,
        })
        .collect();
}

fn level_of(v: i64) -> SkillLevel {
    use SkillLevel as L;
    let all = [
        L::Restricted,
        L::Unskilled,
        L::Basic,
        L::Skilled,
        L::Expert,
        L::Master,
        L::GrandMaster,
    ];
    all.into_iter()
        .find(|l| *l as i64 == v)
        .unwrap_or_else(|| panic!("skill level {v} is not one of C"))
}

/// `skills=[[skill,level,maximum,advance]...]`: a skill not listed is
/// restricted.
fn apply_skills(w: &mut SimulationWorld, list: &Value) {
    let tree = &mut w.hero.skills;
    tree.skills.clear();
    tree.max.clear();
    tree.advance.clear();
    for r in list.as_array().map(Vec::as_slice).unwrap_or_default() {
        let r = ints(r);
        let skill = Skill::ALL.into_iter().find(|s| *s as i64 == r[0]);
        let skill = skill.unwrap_or_else(|| panic!("skill {} is not one of C", r[0]));
        tree.skills.insert(skill, level_of(r[1]));
        tree.max.insert(skill, level_of(r[2]));
        tree.advance.insert(skill, r[3] as u16);
    }
}

/// The lists as the engine has them, written like the C line.
pub(super) fn fields(w: &SimulationWorld, f: &mut Fields) {
    let spells: Vec<Value> = (w.spells.spl_book.iter())
        .map(|s| json!([s.sp_id.obj_index().c_otyp(), s.sp_lev, s.sp_know]))
        .collect();
    let tree = &w.hero.skills;
    let restricted = SkillLevel::Restricted;
    let skills: Vec<Value> = (Skill::ALL.into_iter())
        .filter(|&s| tree.max_level(s) > restricted || tree.level(s) > restricted)
        .map(|s| {
            json!([
                s as i64,
                tree.level(s) as i64,
                tree.max_level(s) as i64,
                tree.practice(s)
            ])
        })
        .collect();
    f.insert("spells".into(), spells.into());
    f.insert("skills".into(), skills.into());
    f.insert("weaponslots".into(), tree.available_slots.into());
    f.insert(ADVANCED.into(), tree.record.len().into());
    f.insert("macurr".into(), json!(w.hero.macurr));
    f.insert("mamax".into(), json!(w.hero.mamax));
    f.insert("amax".into(), json!(w.progress.attr_max));
    // C writes `u.ulevel` entries of each
    let level = w.arena.actors[w.player_id].level as usize;
    let by_level = |v: &[i32]| (0..level).map(|i| v.get(i).copied().unwrap_or(0)).collect();
    let (hp, en): (Vec<i32>, Vec<i32>) = (
        by_level(&w.progress.hp_increments),
        by_level(&w.progress.en_increments),
    );
    f.insert("uhpinc".into(), json!(hp));
    f.insert("ueninc".into(), json!(en));
    super::hero_forms::fields(w, f);
}

/// Whether an older trace lacks the number `field`, which a later one has.
pub(super) fn added(field: &str) -> bool {
    let mut late = NUMS4.iter().chain(super::hero_forms::NUMS5.iter());
    late.any(|n| n.0 == field)
}

/// The names of the lists that differ, of those `want` has.
pub(super) fn compare(got: &Fields, want: &Fields) -> Vec<String> {
    (LISTS
        .iter()
        .chain([&ADVANCED, &super::hero_forms::TRAPINFO]))
    .filter(|k| want.contains_key(**k) && got.get(**k) != want.get(**k))
    .map(|k| (*k).to_string())
    .collect()
}

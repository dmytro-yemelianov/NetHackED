//! The handbook's spell calculator (H1): how often each spell fails. Every number is the
//! engine's `spell_failure` (C `percent_success`), asked of a hero made as the query says.
//!
//! Assumed: she is not confused (a confused caster always fails), can cast at all, and what
//! she wears is as made, with enchantment +0.

use nethacked_data::{ItemKindId as K, RoleId, WornMask};
use nethacked_sim::spell::{book_level, spell_skilltype, Spell, KEEN};
use nethacked_sim::{Attr, SimulationWorld, ALL_WORN};
use nethacked_types::{SkillLevel, MAXULEV};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

/// What the form lets in for Intelligence and Wisdom.
const ATTRIBUTE: (i32, i32) = (3, 25);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    role: String,
    level: u32,
    int: i32,
    wis: i32,
    /// The skill in the school of the spell, the same for every school asked.
    skill: String,
    /// The C names of what is worn, `""` for nothing.
    #[serde(default)]
    suit: String,
    #[serde(default)]
    cloak: String,
    #[serde(default)]
    shield: String,
    #[serde(default)]
    helm: String,
    #[serde(default)]
    gloves: String,
    #[serde(default)]
    boots: String,
    #[serde(default)]
    quarterstaff: bool,
}

#[derive(Serialize)]
struct Line {
    item: &'static str,
    level: u32,
    failure: i32,
}

#[derive(Serialize)]
struct Answer {
    spells: Vec<Line>,
}

/// C `roles[]`'s name of the handbook's role code, and the engine's id of it.
fn role(code: &str) -> (&str, Option<RoleId>) {
    let name = match code {
        "ARCHEOLOGIST" => "Archaeologist",
        "CAVE_DWELLER" => "Caveman",
        "CLERIC" => "Priest",
        other => other,
    };
    let engine = [
        RoleId::Valkyrie,
        RoleId::Wizard,
        RoleId::Barbarian,
        RoleId::Rogue,
        RoleId::Knight,
        RoleId::Monk,
        RoleId::Healer,
        RoleId::Tourist,
        RoleId::Archaeologist,
    ];
    let id = engine
        .into_iter()
        .find(|r| format!("{r:?}").eq_ignore_ascii_case(name));
    (name, id)
}

fn skill_level(name: &str) -> Result<SkillLevel, String> {
    match name {
        "unskilled" => Ok(SkillLevel::Unskilled),
        "basic" => Ok(SkillLevel::Basic),
        "skilled" => Ok(SkillLevel::Skilled),
        "expert" => Ok(SkillLevel::Expert),
        _ => Err(format!("unknown skill level '{name}'")),
    }
}

fn wear(world: &mut SimulationWorld, name: &str, mask: WornMask) -> Result<(), String> {
    if name.is_empty() {
        return Ok(());
    }
    let kind = K::from_c_name(name).ok_or_else(|| format!("unknown item '{name}'"))?;
    let id = world.mksobj(kind, false, false);
    world.setworn(Some(id), mask);
    Ok(())
}

/// A hero as the query has her, with no spell yet.
fn hero(q: &Query) -> Result<SimulationWorld, String> {
    let (low, high) = ATTRIBUTE;
    if [q.int, q.wis].iter().any(|a| !(low..=high).contains(a)) {
        return Err(format!("intelligence and wisdom are from {low} to {high}"));
    }
    if !(1..=MAXULEV).contains(&q.level) {
        return Err(format!("the level is from 1 to {MAXULEV}"));
    }
    let mut world = SimulationWorld::new_with_seed(0);
    let (name, id) = role(&q.role);
    if nethacked_data::roles::role_stats(name).is_none() {
        return Err(format!("unknown role '{}'", q.role));
    }
    (world.role_name, world.role_id) = (name.to_owned(), id);
    let player = world.player_id;
    world.arena.actors[player].level = q.level;
    for (attr, value) in [(Attr::Int, q.int), (Attr::Wis, q.wis)] {
        let i = attr.index();
        world.progress.attr_base[i] = value;
        (world.progress.abon[i], world.progress.atemp[i]) = (0, 0);
    }
    world.setworn(None, ALL_WORN);
    let worn = [
        (&q.suit, WornMask::W_ARM),
        (&q.cloak, WornMask::W_ARMC),
        (&q.shield, WornMask::W_ARMS),
        (&q.helm, WornMask::W_ARMH),
        (&q.gloves, WornMask::W_ARMG),
        (&q.boots, WornMask::W_ARMF),
    ];
    for (name, mask) in worn {
        wear(&mut world, name, mask)?;
    }
    if q.quarterstaff {
        wear(&mut world, K::QUARTERSTAFF.c_name(), WornMask::W_WEP)?;
    }
    Ok(world)
}

fn answer(query: &str) -> Result<String, String> {
    let q: Query = serde_json::from_str(query).map_err(|e| e.to_string())?;
    let skill = skill_level(&q.skill)?;
    let mut world = hero(&q)?;
    let mut spells = Vec::new();
    // only a book that teaches a spell has a school and a level
    for kind in K::all().filter(|k| k.obj_index().kind() == Some(*k)) {
        let Some(school) = spell_skilltype(kind) else {
            continue;
        };
        let level = book_level(kind);
        if level == 0 {
            continue;
        }
        world.hero.skills.skills.insert(school, skill);
        world.spells.spl_book = vec![Spell {
            sp_id: kind,
            sp_lev: level,
            sp_know: KEEN,
        }];
        spells.push(Line {
            item: kind.c_name(),
            level,
            failure: world.spell_failure(0),
        });
    }
    serde_json::to_string(&Answer { spells }).map_err(|e| e.to_string())
}

fn limits() -> String {
    let range = |min: i64, max: i64| serde_json::json!({ "min": min, "max": max });
    let attribute = range(ATTRIBUTE.0.into(), ATTRIBUTE.1.into());
    serde_json::json!({
        "int": attribute,
        "wis": attribute,
        "level": range(1, MAXULEV.into()),
    })
    .to_string()
}

/// The least and the most of each number of the query, as JSON.
#[wasm_bindgen(js_name = spellLimits)]
pub fn spell_limits() -> String {
    limits()
}

/// Every spell with its chance to fail, as JSON; `query` is JSON too.
#[wasm_bindgen(js_name = spellFailures)]
pub fn spell_failures(query: &str) -> Result<String, JsError> {
    answer(query).map_err(|e| JsError::new(&e))
}

#[cfg(test)]
#[path = "spell_calc_tests.rs"]
mod tests;

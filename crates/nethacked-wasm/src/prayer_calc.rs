//! The handbook's prayer calculator (H1): what a prayer begun under the conditions of the
//! query brings. The answer is the engine's `prayer_forecast`; here the hero and the place
//! are only set up.
//!
//! Assumed: she is in her own form, wears and wields nothing that matters, has no ball and
//! chain, is not crowned, and has neither solved the stronghold's tune nor been told of it.

use nethacked_data::ItemKindId as K;
use nethacked_sim::SimulationWorld;
use nethacked_types::{Alignment, BranchId, Tile};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

/// What the form lets in; `prayerLimits` gives it to the page.
const RECORD: (i32, i32) = (-100, 1000);
/// C `LUCKMIN` and `LUCKMAX`, with the 3 of a luckstone.
const LUCK: (i32, i32) = (-13, 13);
const ANGER: (i32, i32) = (0, 100);
const TIMEOUT: (i32, i32) = (0, 100_000);

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Side {
    Lawful,
    Neutral,
    Chaotic,
    /// Moloch's, of an altar only.
    Unaligned,
    /// No altar.
    None,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Trouble {
    None,
    /// Confusion, one of C's minor troubles.
    Minor,
    /// Hit points critically low, one of C's major troubles.
    Major,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    alignment: Side,
    altar: Side,
    #[serde(default)]
    temple: bool,
    record: i32,
    luck: i32,
    anger: i32,
    timeout: i32,
    trouble: Trouble,
    #[serde(default)]
    gehennom: bool,
    #[serde(default)]
    water: bool,
}

fn alignment(side: Side) -> Option<Alignment> {
    match side {
        Side::Lawful => Some(Alignment::Lawful),
        Side::Neutral => Some(Alignment::Neutral),
        Side::Chaotic => Some(Alignment::Chaotic),
        Side::Unaligned => Some(Alignment::Unaligned),
        Side::None => None,
    }
}

fn within(name: &str, value: i32, (low, high): (i32, i32)) -> Result<(), String> {
    match (low..=high).contains(&value) {
        true => Ok(()),
        false => Err(format!("{name} is from {low} to {high}")),
    }
}

/// A hero in the place and the state the query says.
fn hero(q: &Query) -> Result<SimulationWorld, String> {
    within("the alignment record", q.record, RECORD)?;
    within("luck", q.luck, LUCK)?;
    within("the god's anger", q.anger, ANGER)?;
    within("the timeout", q.timeout, TIMEOUT)?;
    let ours = alignment(q.alignment)
        .filter(|&a| a != Alignment::Unaligned)
        .ok_or("the hero is lawful, neutral or chaotic")?;
    let mut world = SimulationWorld::new_with_seed(0);
    let player = world.player_id;
    world.arena.actors[player].alignment = ours;
    world.alignment_record = q.record;
    // C LUCKADD: a luckstone's part is not u.uluck, which alone is clamped.
    let stone = match q.luck {
        l if l > 10 => 3,
        l if l < -10 => -3,
        _ => 0,
    };
    world.gods.moreluck = stone;
    world.player_luck = q.luck - stone;
    (world.gods.ugangr, world.gods.ublesscnt) = (q.anger, q.timeout);
    match q.trouble {
        Trouble::None => {}
        Trouble::Minor => world.hero.afflictions.transient.confused = 1,
        Trouble::Major => {
            let you = &mut world.arena.actors[player];
            (you.hp, you.max_hp) = (1, 20);
        }
    }
    if q.gehennom {
        world.current_branch = BranchId::Gehennom;
    }
    if let Some(align) = alignment(q.altar) {
        let here = world.hero_coord();
        let altar = Tile::Altar {
            align,
            shrine: q.temple,
            sanctum: false,
        };
        world.level.set_tile(here, altar);
        if q.water {
            world.mksobj_at(K::POT_WATER, here, false, false);
        }
    }
    Ok(world)
}

fn answer(query: &str) -> Result<String, String> {
    let q: Query = serde_json::from_str(query).map_err(|e| e.to_string())?;
    let said = hero(&q)?.prayer_forecast();
    serde_json::to_string(&said).map_err(|e| e.to_string())
}

fn limits() -> String {
    let range = |(min, max): (i32, i32)| serde_json::json!({ "min": min, "max": max });
    serde_json::json!({
        "record": range(RECORD),
        "luck": range(LUCK),
        "anger": range(ANGER),
        "timeout": range(TIMEOUT),
    })
    .to_string()
}

/// The least and the most of each number of the query, as JSON.
#[wasm_bindgen(js_name = prayerLimits)]
pub fn prayer_limits() -> String {
    limits()
}

/// What the prayer brings, as JSON; `query` is JSON too.
#[wasm_bindgen(js_name = prayerForecast)]
pub fn prayer_forecast(query: &str) -> Result<String, JsError> {
    answer(query).map_err(|e| JsError::new(&e))
}

#[cfg(test)]
#[path = "prayer_calc_tests.rs"]
mod tests;

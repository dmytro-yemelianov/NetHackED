//! The monsters of the `stage` action: where and what they are, and the
//! states a test or a frontend needs (asleep, tame, peaceful, hiding,
//! disguised, armed, fleeing).
//!
//! ```json
//! {"name":"newt","dx":2,"dy":0,"sleeping":true,"tame":true,"peaceful":true,
//!  "hidden":true,"disguise":"boulder","weapon":"dagger","fleeing":5}
//! ```
//!
//! `disguise` names an object (`M_AP_OBJECT`) or, failing that, a map symbol
//! by its explanation, "doorway" or "altar" (`M_AP_FURNITURE`).

use nethacked_arena::{ItemLocation, MApType};
use nethacked_data::symbols::MAP_SYMS;
use nethacked_sim::{normalize_wish_name, Coord, SimulationWorld};
use nethacked_types::Buc;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StageMonster {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) dx: i32,
    #[serde(default)]
    pub(crate) dy: i32,
    #[serde(default)]
    peaceful: bool,
    #[serde(default)]
    sleeping: bool,
    #[serde(default)]
    tame: bool,
    #[serde(default)]
    hidden: bool,
    disguise: Option<String>,
    weapon: Option<String>,
    /// Turns of flight, at most 127 (C `mfleetim`).
    fleeing: Option<u32>,
}

/// What a disguise stands for, with C's `mappearance`.
fn look_of(w: &SimulationWorld, what: &str) -> Option<(MApType, u32)> {
    let item = w
        .ruleset
        .item(&normalize_wish_name(what))
        .and_then(|d| d.id);
    if let Some(kind) = item {
        return Some((MApType::Object, u32::from(kind.obj_index().c_otyp())));
    }
    let sym = MAP_SYMS
        .iter()
        .position(|s| s.explain.eq_ignore_ascii_case(what));
    sym.map(|s| (MApType::Furniture, s as u32))
}

/// Refuses a name or a word of `m` that the engine does not know.
pub(crate) fn check_monster(w: &SimulationWorld, m: &StageMonster) -> Result<(), String> {
    if let Some(d) = &m.disguise {
        look_of(w, d).ok_or_else(|| format!("unknown disguise '{d}'"))?;
    }
    if let Some(name) = &m.weapon {
        if w.ruleset.item(&normalize_wish_name(name)).is_none() {
            return Err(format!("unknown weapon '{name}'"));
        }
    }
    if m.fleeing.is_some_and(|t| t > 127) {
        return Err("fleeing is at most 127 turns".into());
    }
    Ok(())
}

/// One staged monster, placed from the hero's cell.
pub(crate) fn add_monster(
    w: &mut SimulationWorld,
    m: &StageMonster,
    at: Coord,
) -> Result<(), String> {
    // A fixed stream of its own: the world's RNG is not touched.
    let mut rng = nethacked_sim::default_rng();
    let mut rec = w
        .ruleset
        .create_monster_record(&m.name, at, &mut rng)
        .ok_or_else(|| format!("unknown monster '{}'", m.name))?;
    rec.is_peaceful = m.peaceful;
    let look = m.disguise.as_deref().and_then(|d| look_of(w, d));
    let id = w.arena.spawn_actor(rec);
    if m.tame {
        w.newedog(id);
        w.initedog(id, true);
    }
    let mon = &mut w.arena.actors[id];
    mon.mon.msleeping = m.sleeping;
    mon.mon.mundetected = m.hidden;
    if let Some((kind, look)) = look {
        (mon.mon.m_ap_type, mon.mon.mappearance) = (kind, look);
    }
    if let Some(turns) = m.fleeing {
        mon.is_fleeing = true;
        mon.mon.mfleetim = turns as u8;
    }
    if let Some(name) = &m.weapon {
        arm(w, id, name)?;
    }
    Ok(())
}

/// The monster takes the weapon and wields it (C `mpickobj`, `mw`).
fn arm(w: &mut SimulationWorld, id: nethacked_arena::ActorId, name: &str) -> Result<(), String> {
    let rec = w
        .ruleset
        .create_item_record(
            &normalize_wish_name(name),
            ItemLocation::Limbo,
            Buc::Uncursed,
        )
        .ok_or_else(|| format!("unknown weapon '{name}'"))?;
    let item = w.arena.spawn_item(rec);
    w.mpickobj(id, item, &mut Vec::new());
    w.arena.actors[id].mon.mw = Some(item);
    Ok(())
}

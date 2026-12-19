//! The monsters of the `stage` action: where and what they are, and the
//! states a test or a frontend needs (asleep, tame, peaceful, hiding,
//! disguised, armed, fleeing, carrying, a long worm with its tail).
//!
//! ```json
//! {"name":"newt","dx":2,"dy":0,"sleeping":true,"tame":true,"peaceful":true,
//!  "hidden":true,"disguise":"boulder","weapon":"dagger","fleeing":5,
//!  "carries":[{"name":"gold piece","qty":30},{"name":"leather armor","buc":"cursed"}],
//!  "tail":[[3,0],[4,0]]}
//! ```
//!
//! `carries` puts objects in its pack (C `mpickobj`); the Wizard is staged as
//! `"Wizard of Yendor"`. `tail` names the squares of a long worm's tail from
//! its head on, as offsets from the hero like `dx` and `dy`, each next to the
//! one before.
//!
//! `disguise` names an object (`M_AP_OBJECT`) or, failing that, a map symbol
//! by its explanation, "doorway" or "altar" (`M_AP_FURNITURE`).

use nethacked_arena::{ActorId, ItemLocation, MApType};
use nethacked_data::symbols::MAP_SYMS;
use nethacked_data::MonsterSpeciesId;
use nethacked_sim::{normalize_wish_name, Coord, SimulationWorld};

use crate::stage::{offset, parse_buc};

const LONG_WORM: MonsterSpeciesId = MonsterSpeciesId::LONG_WORM;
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
    #[serde(default)]
    carries: Vec<StageCarry>,
    #[serde(default)]
    tail: Vec<[i32; 2]>,
}

/// An object in a staged monster's pack.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StageCarry {
    name: String,
    qty: Option<u32>,
    buc: Option<String>,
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
    for c in &m.carries {
        if w.ruleset.item(&normalize_wish_name(&c.name)).is_none() {
            return Err(format!("unknown item '{}'", c.name));
        }
        parse_buc(c.buc.as_deref())?;
        if c.qty == Some(0) {
            return Err("qty must be at least 1".into());
        }
    }
    if !m.tail.is_empty() && w.ruleset.monster(&m.name).and_then(|d| d.id) != Some(LONG_WORM) {
        return Err(format!("'{}' has no tail to stage", m.name));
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
) -> Result<ActorId, String> {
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
    for c in &m.carries {
        carry(w, id, c)?;
    }
    Ok(id)
}

/// An object into the monster's pack (C `mpickobj`).
fn carry(w: &mut SimulationWorld, id: ActorId, c: &StageCarry) -> Result<(), String> {
    let buc = parse_buc(c.buc.as_deref())?;
    let mut rec = w
        .ruleset
        .create_item_record(&normalize_wish_name(&c.name), ItemLocation::Limbo, buc)
        .ok_or_else(|| format!("unknown item '{}'", c.name))?;
    let qty = c.qty.unwrap_or(1);
    if qty > 1 {
        rec.weight = rec.weight.saturating_mul(qty);
        rec.quantity = qty;
    }
    let item = w.arena.spawn_item(rec);
    w.mpickobj(id, item, &mut Vec::new());
    Ok(())
}

/// The squares of the tail of `m`, from the hero's cell `here`: each on the
/// map, open, free of any monster and of the others, next to the one before
/// (the head is the first one). Empty for a worm with no tail staged.
pub(crate) fn tail_squares(
    w: &SimulationWorld,
    m: &StageMonster,
    here: Coord,
    taken: &mut Vec<Coord>,
) -> Result<Vec<Coord>, String> {
    let mut prev = offset(here, m.dx, m.dy).ok_or("a worm is off the map")?;
    let mut out = Vec::new();
    for [dx, dy] in &m.tail {
        let at = offset(here, *dx, *dy).ok_or("a tail is off the map")?;
        let near = at.x.abs_diff(prev.x) <= 1 && at.y.abs_diff(prev.y) <= 1;
        let busy = w.arena.actors.values().any(|a| a.coord == at && !a.is_dead);
        if !near || at == prev || !w.level.is_passable(at) || busy || taken.contains(&at) {
            return Err(format!(
                "no room for the tail of '{}' at ({dx}, {dy})",
                m.name
            ));
        }
        taken.push(at);
        out.push(at);
        prev = at;
    }
    Ok(out)
}

/// The worm takes a slot of the table and the staged squares for its tail
/// (C `get_wormno`, `initworm`, `place_worm_seg`).
pub(crate) fn set_tail(w: &mut SimulationWorld, id: ActorId, tail: &[Coord]) -> Result<(), String> {
    if tail.is_empty() {
        return Ok(());
    }
    let wormno = w.get_wormno();
    if wormno == 0 {
        return Err("no room in the table of worms".into());
    }
    w.arena.actors[id].mon.wormno = wormno;
    w.initworm(id, 0);
    let head = w.arena.actors[id].coord;
    let segments = &mut w.worms.segments[usize::from(wormno)];
    *segments = std::iter::once(head).chain(tail.iter().copied()).collect();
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

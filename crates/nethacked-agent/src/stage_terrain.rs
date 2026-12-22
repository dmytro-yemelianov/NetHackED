//! Terrain in the `stage` action.
//!
//! ```json
//! {"terrain":[{"kind":"fountain"},{"kind":"hole","dx":1,"seen":true}]}
//! ```
//!
//! `dx` and `dy` count from the hero (both 0: her own square). `kind` is
//! `fountain`, `sink`, `throne`, `water` (C `POOL`), `lava`, `iron_bars`,
//! `locked_door`, `hole` (a trap, unseen unless `seen`), `box` (a locked large
//! box on the floor) or `buried_box` (one under the ground); `trapped` traps a
//! door or a box.

use nethacked_arena::ItemLocation;
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Coord, DoorState, Tile, TrapType};
use serde::Deserialize;

use crate::stage::{offset, parse_buc};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StageTerrain {
    kind: Kind,
    #[serde(default)]
    dx: i32,
    #[serde(default)]
    dy: i32,
    #[serde(default)]
    seen: bool,
    #[serde(default)]
    trapped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Fountain,
    Sink,
    Throne,
    Water,
    Lava,
    IronBars,
    LockedDoor,
    Hole,
    Box,
    BuriedBox,
}

/// Every square is on the map, and a hole has a floor to be dug in.
pub(crate) fn check_terrain(w: &SimulationWorld, list: &[StageTerrain]) -> Result<(), String> {
    for t in list {
        let at = offset(w.hero_coord(), t.dx, t.dy).ok_or("terrain off the map")?;
        let floor = matches!(w.level.get_tile(at), Tile::Room | Tile::Corr);
        if t.kind == Kind::Hole && (!floor || w.level.traps.contains_key(&at)) {
            return Err(format!("no floor for a hole at ({}, {})", at.x, at.y));
        }
    }
    Ok(())
}

/// Lays the staged terrain around the hero.
pub(crate) fn apply_terrain(
    w: &mut SimulationWorld,
    list: &[StageTerrain],
    events: &mut Vec<GameEvent>,
) -> Result<(), String> {
    for t in list {
        let at = offset(w.hero_coord(), t.dx, t.dy).ok_or("terrain off the map")?;
        lay(w, t, at, events)?;
    }
    if !list.is_empty() {
        w.vision_recalc();
    }
    Ok(())
}

fn lay(
    w: &mut SimulationWorld,
    t: &StageTerrain,
    at: Coord,
    events: &mut Vec<GameEvent>,
) -> Result<(), String> {
    match t.kind {
        Kind::Hole => {
            if !w.maketrap(at, TrapType::Hole, events) {
                return Err(format!("no hole at ({}, {})", at.x, at.y));
            }
            if let Some(trap) = w.level.traps.get_mut(&at) {
                trap.tseen = t.seen;
            }
        }
        Kind::Box => add_box(w, ItemLocation::Floor(at), t.trapped)?,
        Kind::BuriedBox => add_box(w, ItemLocation::Buried(at), t.trapped)?,
        kind => set_square(w, kind, at, t.trapped),
    }
    Ok(())
}

fn set_square(w: &mut SimulationWorld, kind: Kind, at: Coord, trapped: bool) {
    let tile = match kind {
        Kind::Fountain => Tile::Fountain {
            looted: false,
            warned: false,
            blessed: false,
        },
        Kind::Sink => Tile::Sink {
            pudding: false,
            dishwasher: false,
            ring: false,
        },
        Kind::Throne => Tile::Throne { looted: false },
        Kind::Water => Tile::Pool,
        Kind::Lava => Tile::Lava,
        Kind::IronBars => Tile::IronBars,
        Kind::LockedDoor => Tile::Door {
            state: DoorState::Locked,
            trapped,
        },
        Kind::Hole | Kind::Box | Kind::BuriedBox => return,
    };
    w.level.set_tile(at, tile);
    let flags = &mut w.level.flags;
    match kind {
        Kind::Fountain => flags.nfountains = flags.nfountains.saturating_add(1),
        Kind::Sink => flags.nsinks = flags.nsinks.saturating_add(1),
        _ => {}
    }
}

/// A locked, empty large box at `loc`.
fn add_box(w: &mut SimulationWorld, loc: ItemLocation, trapped: bool) -> Result<(), String> {
    let mut rec = w
        .ruleset
        .create_item_record("large box", loc, parse_buc(None)?)
        .ok_or("unknown item 'large box'")?;
    rec.obj.o_id = w.next_ident();
    rec.locked = true;
    rec.trapped = trapped;
    w.arena.spawn_item(rec);
    Ok(())
}

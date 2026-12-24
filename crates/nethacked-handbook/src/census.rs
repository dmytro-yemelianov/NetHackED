//! What stands on a level: each thing by its code, with its number of them.

use std::collections::BTreeMap;

use nethacked_arena::{ActorSpecies, ItemLocation};
use nethacked_data::ItemKindId;
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, Tile, TrapType, COLNO, ROWNO};

use crate::{rows, text, OBJECTS};

/// Things by code.
pub(crate) type Count = BTreeMap<String, u32>;

/// The kinds of things a level is counted by.
pub(crate) const KINDS: [&str; 5] = ["monsters", "items", "artifacts", "features", "traps"];

/// The squares worth a word, by the code of their map symbol (`S_<code>`).
pub(crate) const FEATURES: [&str; 10] = [
    "altar", "bars", "fountain", "grave", "ice", "lava", "pool", "sink", "throne", "tree",
];

fn feature(tile: &Tile) -> Option<&'static str> {
    Some(match tile {
        Tile::Altar { .. } => "altar",
        Tile::IronBars => "bars",
        Tile::Fountain { .. } => "fountain",
        Tile::Grave { .. } => "grave",
        Tile::Ice { .. } => "ice",
        Tile::Lava => "lava",
        Tile::Pool | Tile::Moat => "pool",
        Tile::Sink { .. } => "sink",
        Tile::Throne { .. } => "throne",
        Tile::Tree { .. } => "tree",
        _ => return None,
    })
}

/// Each trap with the code of its map symbol (defsym.h): `S_arrow_trap` and
/// the ones after it are in the order of C's trap numbers.
// C: display.h trap_to_defsym
pub(crate) fn trap_codes() -> Vec<(TrapType, String)> {
    let symbols = rows(crate::words::SYMBOLS, "map_symbol");
    let ids: Vec<&str> = symbols.iter().filter_map(|r| text(r, "id")).collect();
    let first = ids.iter().position(|id| *id == "S_arrow_trap");
    let first = first.expect("the first trap's symbol");
    let code = |trap: TrapType| {
        let id = ids[first + trap.ttyp() as usize - 1];
        (trap, id.trim_start_matches("S_").to_owned())
    };
    TrapType::ALL.into_iter().map(code).collect()
}

/// The names the census needs of the tables.
pub(crate) struct Names {
    /// `objects[]` ids by C index.
    objects: Vec<String>,
    traps: Vec<(TrapType, String)>,
}

impl Names {
    pub(crate) fn new() -> Self {
        let id = |row: serde_json::Map<String, serde_json::Value>| {
            text(&row, "id").expect("an id").to_owned()
        };
        Names {
            objects: rows(OBJECTS, "object").into_iter().map(id).collect(),
            traps: trap_codes(),
        }
    }

    fn object(&self, kind: ItemKindId) -> String {
        self.objects[kind.obj_index().index()].clone()
    }

    fn trap(&self, trap: TrapType) -> String {
        let found = self.traps.iter().find(|t| t.0 == trap);
        found.expect("every trap has a symbol").1.clone()
    }
}

fn add(count: &mut Count, code: String) {
    *count.entry(code).or_default() += 1;
}

/// What is on `world`'s level, one count to each of [`KINDS`]. An object is
/// one however many are in its stack; `counted` says where an object is
/// looked for.
pub(crate) fn census(
    world: &SimulationWorld,
    names: &Names,
    counted: fn(&ItemLocation) -> bool,
) -> [Count; 5] {
    let [mut monsters, mut items, mut artifacts, mut features, mut traps]: [Count; 5] =
        Default::default();
    for (id, actor) in world.arena.actors.iter() {
        if id == world.player_id || actor.is_dead {
            continue;
        }
        if let Some(ActorSpecies::Vanilla(species)) = &actor.species {
            add(&mut monsters, species.clone());
        }
    }
    for (_, item) in world.arena.items.iter() {
        if !counted(&item.location) {
            continue;
        }
        if let Some(artifact) = &item.artifact_id {
            // `artifacts.toml` writes C's `ART_*` without its prefix
            add(
                &mut artifacts,
                artifact.trim_start_matches("ART_").to_owned(),
            );
        } else if let Some(kind) = world.otyp_of(item) {
            add(&mut items, names.object(kind));
        }
    }
    for x in 1..COLNO {
        for y in 0..ROWNO {
            let tile = world.level.get_tile(Coord::new_unchecked(x, y));
            if let Some(code) = feature(tile) {
                add(&mut features, code.to_owned());
            }
        }
    }
    for (_, trap) in world.level.traps.iter() {
        add(&mut traps, names.trap(trap.trap_type));
    }
    [monsters, items, artifacts, features, traps]
}

/// Keep of `kept` what `next` has too, at the smaller number.
pub(crate) fn intersect(kept: &mut Count, next: &Count) {
    kept.retain(|code, count| {
        *count = (*count).min(next.get(code).copied().unwrap_or(0));
        *count > 0
    });
}

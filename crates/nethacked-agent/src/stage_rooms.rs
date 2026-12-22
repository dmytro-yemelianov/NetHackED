//! The `room` of a stage: a shop with its keeper and goods, a temple with its priest, or a
//! vault whose guard is due, on a level of its own made by the engine's makers.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::monster_tables::SHTYPES;
use nethacked_dungeon::room::rtype::{OROOM, SHOPBASE, TEMPLE, VAULT};
use nethacked_dungeon::room::{FILL_NORMAL, ROOMOFFSET};
use nethacked_dungeon::{DungeonLevel, RoomType};
use nethacked_sim::{normalize_wish_name, Coord, GameEvent, SimulationWorld};
use nethacked_types::{Alignment, DoorState, Tile};
use serde::Deserialize;

use crate::stage::Stage;

/// `{"shop": {"type": "delicatessen", "unpaid": "dagger"}}`, `{"temple": {"aligned": false,
/// "tended": true}}` or `{"vault": {}}`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum StageRoom {
    Shop {
        /// C `shtypes[]`: its name, its annotation or its number.
        r#type: String,
        /// An object the hero carries, on the shop's bill.
        unpaid: Option<String>,
    },
    Temple {
        /// The altar and the priest are of the hero's alignment.
        #[serde(default = "yes")]
        aligned: bool,
        /// The priest is in his temple.
        #[serde(default = "yes")]
        tended: bool,
    },
    Vault {},
}

fn yes() -> bool {
    true
}

/// The number of a shop type in C's `shtypes[]`.
pub(crate) fn shop_type(name: &str) -> Result<usize, String> {
    let named = |i: usize| {
        let sh = &SHTYPES[i];
        // typed: the shop type a client names in its stage JSON
        sh.name.eq_ignore_ascii_case(name)
            || sh.annotation.is_some_and(|a| a.eq_ignore_ascii_case(name))
            || name.parse() == Ok(i)
    };
    (0..SHTYPES.len())
        .find(|&i| named(i))
        .ok_or_else(|| format!("unknown shop type '{name}'"))
}

/// The inside of the staged room; its door is in the south wall.
const ROOM: (i32, i32, i32, i32) = (10, 5, 16, 9);

/// Makes the staged room on an empty level and puts the hero into it: the others on the
/// level and what lay on its floor are gone. What entering says goes into `events`.
pub(crate) fn build_room(
    w: &mut SimulationWorld,
    room: &StageRoom,
    events: &mut Vec<GameEvent>,
) -> Result<(), String> {
    clear_level(w);
    let from = match room {
        StageRoom::Shop { r#type, .. } => {
            build_shop(w, shop_type(r#type)?, events);
            Coord::new_unchecked(13, 7)
        }
        StageRoom::Temple { aligned, tended } => {
            build_temple(w, *aligned, *tended, events);
            Coord::new_unchecked(13, 9)
        }
        StageRoom::Vault {} => build_vault(w, events),
    };
    let at = free_square(w, from).ok_or("no room for the hero")?;
    let hero = w.player_id;
    w.arena.actors[hero].coord = at;
    events.extend(w.check_special_room(false, at, at));
    if matches!(room, StageRoom::Vault {}) {
        w.vault_summon_gd(); // C: the guard comes with the next turn
    }
    Ok(())
}

fn clear_level(w: &mut SimulationWorld) {
    let hero = w.player_id;
    w.set_ustuck(None); // who held her is gone with the others
    w.arena.actors.retain(|id, _| id == hero);
    let floor: Vec<ItemId> = w
        .arena
        .items
        .iter()
        .filter(|(_, i)| matches!(i.location, ItemLocation::Floor(_) | ItemLocation::Buried(_)))
        .map(|(id, _)| id)
        .collect();
    for id in floor {
        w.arena.items.remove(id);
    }
    w.level = DungeonLevel::new_solid(Tile::Stone);
    w.hero.mount = None;
    w.hero_rooms = Default::default();
    // out of the way of the makers
    w.arena.actors[hero].coord = Coord::new_unchecked(60, 15);
}

/// A lit ordinary room with one closed door, C's square for a shop or a temple.
fn carve_room_with_door(w: &mut SimulationWorld) {
    w.add_room(ROOM, true, OROOM, false);
    w.topologize(0);
    let door = Coord::new_unchecked(13, ROOM.3 as usize + 1);
    let closed = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(door, closed);
    w.add_door(door, 0);
}

fn build_shop(w: &mut SimulationWorld, shp: usize, events: &mut Vec<GameEvent>) {
    carve_room_with_door(w);
    let room = &mut w.level.rooms[0];
    (room.rtype, room.room_type) = (SHOPBASE + shp as i8, RoomType::Shop);
    w.topologize(0);
    w.stock_room(shp as i32, 0, events);
}

/// The temple `mktemple` makes, then turned to the alignment and tending asked for.
fn build_temple(w: &mut SimulationWorld, aligned: bool, tended: bool, ev: &mut Vec<GameEvent>) {
    carve_room_with_door(w);
    w.do_mkroom(i32::from(TEMPLE), ev);
    let mine = w.arena.actors[w.player_id].alignment;
    let other = match mine {
        Alignment::Lawful => Alignment::Chaotic,
        _ => Alignment::Lawful,
    };
    let align = if aligned { mine } else { other };
    w.level.rooms[0].room_type = RoomType::Temple { alignment: align };
    let priest = w.findpriest(ROOMOFFSET);
    let shrine = priest
        .and_then(|p| w.arena.actors[p].mon.epri.as_ref())
        .map(|e| Coord::new_unchecked(e.shrpos.x as usize, e.shrpos.y as usize));
    if let Some(shrine) = shrine {
        w.level.set_tile(shrine, Tile::Altar { align });
    }
    let Some(priest) = priest else { return };
    if let Some(epri) = w.arena.actors[priest].mon.epri.as_mut() {
        epri.shralign = match align {
            Alignment::Chaotic => -1,
            Alignment::Neutral => 0,
            _ => 1,
        };
    }
    if !tended {
        w.mongone(priest, ev);
    }
}

/// A two by two vault, and a corridor away from it for the guard to come from. The hero's
/// square.
fn build_vault(w: &mut SimulationWorld, events: &mut Vec<GameEvent>) -> Coord {
    w.add_room((10, 5, 11, 6), true, VAULT, false);
    w.topologize(0);
    for y in 3..=12 {
        w.level.set_tile(Coord::new_unchecked(16, y), Tile::Corr);
    }
    // C `make_vault` then `fill_special_room`, which lays the gold and sets `has_vault`.
    w.level.rooms[0].needfill = FILL_NORMAL;
    w.fill_special_room(0, events);
    Coord::new_unchecked(10, 5)
}

/// `from`, or the first floor square of its room with nobody on it.
fn free_square(w: &SimulationWorld, from: Coord) -> Option<Coord> {
    let empty = |c: &Coord| {
        *w.level.get_tile(*c) == Tile::Room && !w.arena.actors.values().any(|a| a.coord == *c)
    };
    if empty(&from) {
        return Some(from);
    }
    (ROOM.0..=ROOM.2)
        .flat_map(|x| (ROOM.1..=ROOM.3).map(move |y| (x as usize, y as usize)))
        .map(|(x, y)| Coord::new_unchecked(x, y))
        .find(empty)
}

/// A staged room's names, before anything changes.
pub(crate) fn check_room(w: &SimulationWorld, st: &Stage) -> Result<(), String> {
    let Some(room) = &st.room else {
        return Ok(());
    };
    if !st.monsters.is_empty() {
        return Err("a staged room takes no monsters".into());
    }
    if let StageRoom::Shop { r#type, unpaid } = room {
        shop_type(r#type)?;
        if let Some(name) = unpaid {
            if w.ruleset.item(&normalize_wish_name(name)).is_none() {
                return Err(format!("unknown item '{name}'"));
            }
        }
    }
    Ok(())
}

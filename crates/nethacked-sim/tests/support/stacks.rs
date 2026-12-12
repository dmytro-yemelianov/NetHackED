//! A hero on a bare lit floor and her stacks, for the tests of the pack.

#![allow(dead_code)] // each test file takes what it needs

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{CharacterConfig, ItemKindId as K, RoleId};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, Locale, Tile};

pub const HERE: Coord = Coord::new_unchecked(10, 5);

/// A Valkyrie with her kit, alone at (10,5) of a lit floor.
pub fn hero_with_kit() -> SimulationWorld {
    let config = CharacterConfig {
        role: RoleId::Valkyrie,
        ..CharacterConfig::default()
    };
    let mut w = SimulationWorld::new_with_character(3, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    let hers = ItemLocation::CarriedBy(pid);
    w.arena.items.retain(|_, item| item.location == hers);
    w.unpaid_items.clear();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.arena.actors[pid].coord = HERE;
    w
}

/// The same hero with an empty pack, whose next letter is `a`.
pub fn hero() -> SimulationWorld {
    let mut w = hero_with_kit();
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.arena.items.clear();
    w.lastinvnr = 51; // C u.clear_inventory
    w
}

/// `quan` new `kind` on the floor at `at`, uncursed +0, and no more known of
/// them than C's `mksobj` leaves.
pub fn floor(w: &mut SimulationWorld, kind: K, quan: u32, at: Coord) -> ItemId {
    let at = ItemLocation::Floor(at);
    let rec = w.ruleset.create_item_record_by_id(kind, at, Buc::Uncursed);
    let id = w.arena.spawn_item(rec.unwrap());
    let item = &mut w.arena.items[id];
    item.quantity = quan;
    let o = &mut item.obj;
    (o.known, o.dknown, o.bknown, o.rknown) = (false, false, false, false);
    let weight = w.weight(id);
    w.arena.items[id].weight = weight;
    id
}

/// The same in the pack, with a letter of its own.
pub fn carry(w: &mut SimulationWorld, kind: K, quan: u32) -> ItemId {
    let id = floor(w, kind, quan, HERE);
    w.arena.items[id].obj.dknown = true;
    w.addinv_nomerge(id, &mut Vec::new())
}

pub fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

pub fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    lines(&w.step_player_action(action))
}

pub fn index(w: &SimulationWorld, id: ItemId) -> usize {
    w.invent().iter().position(|c| *c == id).unwrap()
}

/// The letters of the pack and how many of each.
pub fn pack(w: &SimulationWorld) -> Vec<(char, u32)> {
    let ids = w.invent().into_iter();
    ids.map(|id| (w.inv_letter(id), w.arena.items[id].quantity))
        .collect()
}

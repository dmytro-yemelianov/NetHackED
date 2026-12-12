//! A hero with an empty pack, and the objects she is given, as the traces of
//! the inventory start (`u.clear_inventory` in their Lua setups).
#![allow(dead_code)]

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{objclass, CharacterConfig, ItemKindId as K, ObjIdx, RoleId};
use nethacked_sim::oracle::{Draw, Trace, TraceEvent};
use nethacked_sim::{ActionAst, GameEvent, InvRow, SimulationWorld, ALL_WORN};
use nethacked_types::{Buc, Coord, Locale, Tile};

pub const HERE: Coord = Coord::new_unchecked(10, 5);

/// A Valkyrie alone at (10,5) of a lit floor, whose next letter is `a`.
pub fn hero() -> SimulationWorld {
    let config = CharacterConfig {
        role: RoleId::Valkyrie,
        ..CharacterConfig::default()
    };
    let mut w = SimulationWorld::new_with_character(3, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, ALL_WORN);
    w.arena.items.clear();
    w.unpaid_items.clear();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.arena.actors[pid].coord = HERE;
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
    item.weight = item.weight / item.quantity * quan;
    item.quantity = quan;
    let o = &mut item.obj;
    (o.known, o.dknown, o.bknown) = (false, false, false);
    (o.rknown, o.cknown, o.lknown) = (false, false, false);
    id
}

/// The same in the pack, seen, with a letter of its own.
pub fn carry(w: &mut SimulationWorld, kind: K, quan: u32) -> ItemId {
    let id = floor(w, kind, quan, HERE);
    w.observe_object(id);
    w.addinv_nomerge(id, &mut Vec::new())
}

/// Gives `kind` the `look` that the trace's game shows, and its old look to
/// the type that had it; its name is not known.
pub fn set_look(w: &mut SimulationWorld, kind: K, look: &str) {
    w.set_oc_name_known(kind, false);
    if w.oc_descr(kind) == Some(look) {
        return; // a bag's look is every bag's
    }
    let idx = kind.obj_index();
    let mut rows = (0..ObjIdx::COUNT as u16).map(ObjIdx);
    let other = rows
        .find(|i| objclass(*i).class == objclass(idx).class && w.oc_descr_at(*i) == Some(look))
        .expect(look);
    let (a, b) = (w.oc_descr_idx_at(idx), w.oc_descr_idx_at(other));
    w.set_oc_descr_idx_at(idx, b);
    w.set_oc_descr_idx_at(other, a);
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

/// The letters of the pack and how many of each.
pub fn pack(w: &SimulationWorld) -> Vec<(char, u32)> {
    let ids = w.invent().into_iter();
    ids.map(|id| (w.inv_letter(id), w.arena.items[id].quantity))
        .collect()
}

/// The headings and texts of a menu's rows, as a trace's `menu` lines.
pub fn texts(rows: &[InvRow]) -> Vec<String> {
    let text = |row: &InvRow| match row {
        InvRow::Heading(text) | InvRow::Item { text, .. } => text.clone(),
    };
    rows.iter().map(text).collect()
}

/// The letters of a menu's rows.
pub fn letters(rows: &[InvRow]) -> String {
    let letter = |row: &InvRow| match row {
        InvRow::Item { letter, .. } => Some(*letter),
        InvRow::Heading(_) => None,
    };
    rows.iter().filter_map(letter).collect()
}

/// One command of a trace: from its `cmd key` to the next command's.
pub struct Step {
    pub key: String,
    pub asks: Vec<String>,
    pub menu: Vec<String>,
    pub said: Vec<String>,
    pub draws: Vec<Draw>,
}

/// The commands of a trace. The keys that answer `getobj`'s prompt after a
/// count (`cmd yn 1`, `cmd key a`) are no commands.
pub fn steps(t: &Trace) -> Vec<Step> {
    let mut all: Vec<Step> = Vec::new();
    let mut counting = false;
    for e in &t.events {
        match e {
            TraceEvent::Cmd(c) => match c.strip_prefix("key ") {
                Some(key) if !counting => all.push(Step {
                    key: key.into(),
                    asks: vec![],
                    menu: vec![],
                    said: vec![],
                    draws: vec![],
                }),
                _ => {
                    let digit = |yn: &str| yn.chars().all(|c| c.is_ascii_digit());
                    counting = c.strip_prefix("yn ").is_some_and(digit);
                }
            },
            TraceEvent::Ask(a) => all.last_mut().unwrap().asks.push(a.clone()),
            TraceEvent::Menu(m) => all.last_mut().unwrap().menu.push(m.trim().into()),
            TraceEvent::Msg(m) => all.last_mut().unwrap().said.push(m.clone()),
            TraceEvent::Rng(d) => all.last_mut().unwrap().draws.push(d.clone()),
            _ => {}
        }
    }
    all
}

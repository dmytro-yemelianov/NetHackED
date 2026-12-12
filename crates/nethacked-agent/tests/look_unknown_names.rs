//! GR1-4: what the hero stands on, steps on or looks at never tells the true
//! name of a type she does not know.
//!
//! C reference: `invent.c look_here` (`doname`), `pickup.c check_here`,
//! `pager.c look_at_object` (`distant_name` with `doname`).
//!
//! A3: the same walk over every row a client gets of a carried object: the
//! inventory, the `i` menu, the rows GraphQL and wasm carry (their JSON).

use nethacked_agent::{AgentSession, Answer, Command, MenuMode, PromptKind, Reply};
use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::ObjIdx;
use nethacked_sim::{SimulationWorld, COLNO, ROWNO};
use nethacked_types::{Buc, Coord, Direction, Tile};

const HERO: Coord = Coord::new_unchecked(40, 10);
/// One step east of the hero.
const NEXT: Coord = Coord::new_unchecked(41, 10);
/// Two squares from where the hero stands after that step.
const FAR: Coord = Coord::new_unchecked(43, 10);

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// A lit walled room (floor x 35..=45, y 6..=14) holding only the hero.
fn lit_room() -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(7);
    let others: Vec<ActorId> = w
        .arena
        .actors
        .iter()
        .filter(|(_, a)| !a.is_player)
        .map(|(id, _)| id)
        .collect();
    for id in others {
        w.arena.destroy_actor(id);
    }
    w.arena.items = Default::default();
    w.set_uwep(None);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.set_dressing(None);
    w.set_uquiver(None);
    w.unpaid_items.clear();
    w.level.traps.clear();
    w.level.rooms.clear();
    w.level.is_dark = false;
    for x in 0..COLNO {
        for y in 0..ROWNO {
            w.level.set_tile(at(x, y), Tile::Stone);
        }
    }
    for x in 34..=46 {
        w.level.set_tile(at(x, 5), Tile::Wall { horizontal: true });
        w.level.set_tile(at(x, 15), Tile::Wall { horizontal: true });
    }
    for y in 6..=14 {
        w.level
            .set_tile(at(34, y), Tile::Wall { horizontal: false });
        w.level
            .set_tile(at(46, y), Tile::Wall { horizontal: false });
        for x in 35..=45 {
            w.level.set_tile(at(x, y), Tile::Room);
        }
    }
    w.arena.actors.get_mut(w.player_id).unwrap().coord = HERO;
    w
}

/// One object of `idx` on `c`, as a found object: not yet seen up close.
fn put_unseen(w: &mut SimulationWorld, idx: ObjIdx, c: Coord) -> bool {
    put_at(w, idx, ItemLocation::Floor(c))
}

fn put_at(w: &mut SimulationWorld, idx: ObjIdx, loc: ItemLocation) -> bool {
    let Some(kind) = idx.kind() else {
        return false;
    };
    let Some(mut item) = w.ruleset.create_item_record_by_id(kind, loc, Buc::Uncursed) else {
        return false;
    };
    (item.obj.known, item.obj.dknown, item.obj.bknown) = (false, false, false);
    w.arena.spawn_item(item);
    true
}

fn lines(reply: Reply) -> Vec<String> {
    match reply {
        Reply::Done { messages, .. } => messages,
        other => panic!("expected Done, got {other:?}"),
    }
}

/// Whether `text` holds `name` as whole words.
fn has_word(text: &str, name: &str) -> bool {
    let (text, name) = (text.to_lowercase(), name.to_lowercase());
    text.match_indices(&name).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + name.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// The types of unknown name that have a look of their own, with their true
/// names.
fn unknown_types() -> Vec<(ObjIdx, String)> {
    let probe = lit_room();
    let types: Vec<(ObjIdx, String)> = ObjIdx::all()
        .filter_map(|idx| {
            let t = probe.type_view(idx);
            let (descr, actual) = (t.descr?, t.actual?);
            (!t.name_known && descr != actual).then_some((idx, actual))
        })
        .collect();
    assert!(types.len() > 100, "{} types with a look", types.len());
    types
}

/// Every text a client gets of the pack of `s`: the carried rows, the rows
/// of `inventory_rows` as JSON (GraphQL and wasm send that JSON) and the
/// lines of the `i` menu.
fn pack_texts(s: &mut AgentSession) -> Vec<String> {
    let mut texts: Vec<String> = s.inventory().into_iter().map(|i| i.name).collect();
    texts.push(serde_json::to_string(&s.inventory_rows()).unwrap());
    match s.command(Command::Inventory, &[]) {
        Reply::Ask(p) => match p.kind {
            PromptKind::Menu { items, mode } => {
                assert_eq!(mode, MenuMode::None, "the inventory picks nothing");
                texts.extend(items.into_iter().map(|i| i.text));
            }
            other => panic!("expected a menu, got {other:?}"),
        },
        other => panic!("expected the inventory menu, got {other:?}"),
    }
    texts
}

#[test]
fn carried_unknown_types_keep_their_looks_in_every_row() {
    let (mut leaks, mut checked) = (Vec::new(), 0);
    for (idx, actual) in unknown_types() {
        let mut w = lit_room();
        let me = nethacked_arena::ItemLocation::CarriedBy(w.player_id);
        if !put_at(&mut w, idx, me) {
            continue;
        }
        let mut s = AgentSession::new_with_world(w).unwrap();
        checked += 1;
        for text in pack_texts(&mut s).iter().filter(|t| has_word(t, &actual)) {
            leaks.push(format!("{actual}: {text}"));
        }
    }
    assert!(checked > 100, "{checked} types carried");
    assert!(
        leaks.is_empty(),
        "{} leaks, first: {:?}",
        leaks.len(),
        &leaks[..leaks.len().min(8)]
    );
}

#[test]
fn unknown_types_keep_their_looks_under_and_near_the_hero() {
    let types = unknown_types();
    let mut leaks = Vec::new();
    for (idx, actual) in types {
        let mut w = lit_room();
        if !(put_unseen(&mut w, idx, NEXT) && put_unseen(&mut w, idx, FAR)) {
            continue;
        }
        let mut s = AgentSession::new_with_world(w).unwrap();
        let mut texts = lines(s.command(Command::Move(Direction::East), &[]));
        texts.extend(lines(s.command(Command::Look, &[])));
        texts.extend(lines(s.command(Command::Glance, &[Answer::Position(FAR)])));
        let by_map = [Answer::Menu(vec![0]), Answer::Position(FAR)];
        texts.extend(lines(s.command(Command::WhatIs, &by_map)));
        for text in texts.iter().filter(|t| has_word(t, &actual)) {
            leaks.push(format!("{actual}: {text}"));
        }
    }
    assert!(
        leaks.is_empty(),
        "{} leaks, first: {:?}",
        leaks.len(),
        &leaks[..leaks.len().min(8)]
    );
}

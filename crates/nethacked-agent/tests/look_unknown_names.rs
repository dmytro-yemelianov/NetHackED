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
use nethacked_data::{ItemKindId, ObjIdx};
use nethacked_sim::{SimulationWorld, COLNO, ROWNO};
use nethacked_types::{Buc, Coord, Direction, ItemClass, Tile};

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
    w.level.lit = None; // no grid of light: the rooms answer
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

/// The texts of the menu `cmd` asks with after `answers`, and its question.
fn menu_texts(s: &mut AgentSession, cmd: Command, answers: &[Answer]) -> Vec<String> {
    let Reply::Ask(p) = s.command(cmd.clone(), answers) else {
        panic!("{cmd:?} asks nothing");
    };
    let PromptKind::Menu { items, .. } = p.kind else {
        panic!("{cmd:?} has no menu: {:?}", p.kind);
    };
    let texts = items.into_iter().map(|i| i.text);
    texts.chain([p.text]).collect()
}

/// What a reply shows: a question, a window or lines.
fn shown(reply: Reply) -> Vec<String> {
    match reply {
        Reply::Ask(p) => match p.kind {
            PromptKind::Page { lines } => lines,
            _ => vec![p.text],
        },
        Reply::Refused { message } => vec![message],
        other => lines(other),
    }
}

/// The answer that picks the row with the key `key` in the first menu of
/// `cmd`.
fn row(s: &mut AgentSession, cmd: Command, key: char) -> Answer {
    let Reply::Ask(p) = s.command(cmd, &[]) else {
        panic!("no menu");
    };
    let PromptKind::Menu { items, .. } = p.kind else {
        panic!("no menu: {:?}", p.kind);
    };
    let row = items.iter().position(|i| i.keys.contains(key));
    Answer::Menu(vec![row.unwrap_or_else(|| panic!("no {key} in {items:?}"))])
}

/// The texts of `I`, of `C` for the object `letter`, and of the lists of
/// discoveries.
fn naming_texts(mut w: SimulationWorld, letter: char) -> Vec<String> {
    // an object of another class, for a menu of classes, whose row of what
    // was just picked up names the one object
    let hers = ItemLocation::CarriedBy(w.player_id);
    let apple = w
        .ruleset
        .create_item_record_by_id(ItemKindId::APPLE, hers, Buc::Uncursed);
    let apple = w.arena.spawn_item(apple.unwrap());
    w.arena.items[apple].obj.invlet = 'Z';
    for id in w.invent() {
        w.arena.items[id].obj.pickup_prev = w.inv_letter(id) == letter;
    }
    let s = &mut AgentSession::new_with_world(w).unwrap();
    let just_picked_up = row(s, Command::InventType, 'P');
    let mut texts = menu_texts(s, Command::InventType, &[]);
    texts.extend(menu_texts(s, Command::InventType, &[just_picked_up]));
    let item = Answer::Item(letter);
    let what = row(s, Command::Call, 'i');
    texts.extend(shown(s.command(Command::Call, &[what, item.clone()])));
    let what = row(s, Command::Call, 'o');
    let reply = s.command(Command::Call, &[what.clone(), item.clone()]);
    let callable = matches!(reply, Reply::Ask(_));
    texts.extend(shown(reply));
    if callable {
        // with a name, the type is in the menu that renames
        let odd = Answer::Text("odd".into());
        lines(s.command(Command::Call, &[what, item, odd]));
        let what = row(s, Command::Call, 'd');
        texts.extend(menu_texts(s, Command::Call, &[what.clone()]));
        let first = Answer::Menu(vec![1]);
        texts.extend(shown(s.command(Command::Call, &[what, first])));
    }
    texts.extend(shown(s.command(Command::Discoveries, &[])));
    texts
}

/// A2, A1: the menus that list objects on the floor and in the pack.
#[test]
fn the_menus_of_the_commands_keep_the_looks() {
    let (mut leaks, mut checked) = (Vec::new(), 0);
    // what she knows from the start: "orcish chain mail" is no scroll of mail
    let mut s = AgentSession::new_with_world(lit_room()).unwrap();
    let known = shown(s.command(Command::Discoveries, &[]));
    let is_known = |t: &str| known.iter().any(|k| k.ends_with(t));
    for (idx, actual) in unknown_types() {
        let mut w = lit_room();
        // venom never lies on a floor, and C's `,` does not list it
        let venom = w.type_view(idx).class == ItemClass::Venom;
        if venom || !(put_unseen(&mut w, idx, HERO) && put_unseen(&mut w, idx, HERO)) {
            continue;
        }
        let mut s = AgentSession::new_with_world(w).unwrap();
        checked += 1;
        let mut texts = menu_texts(&mut s, Command::Pickup, &[]);
        let all = [Answer::Menu((0..texts.len()).collect())];
        texts.extend(lines(s.command(Command::Pickup, &all)));
        let letter = s.inventory()[0].letter;
        let used = [Answer::Item(letter), Answer::YesNo('?')];
        texts.extend(menu_texts(&mut s, Command::Adjust, &used));
        texts.extend(naming_texts(s.world().clone(), letter));
        let leak = |t: &&String| has_word(t, &actual) && !is_known(t);
        for text in texts.iter().filter(leak) {
            leaks.push(format!("{actual}: {text}"));
        }
    }
    assert!(checked > 100, "{checked} types");
    let first = &leaks[..leaks.len().min(8)];
    assert!(leaks.is_empty(), "{} leaks, first: {first:?}", leaks.len());
}

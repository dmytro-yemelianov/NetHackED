//! The far look of `;` and `/` at an object (finding F74), against the trace
//! `farlook`: C names what the map shows, not what lies there, and makes the
//! object for it with a draw. A client's look under its cursor draws nothing.

use nethacked_agent::{AgentSession, Answer, Command};
use nethacked_arena::ItemLocation;
use nethacked_core::Reply;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_sim::oracle::{self, Draw, TraceEvent};
use nethacked_sim::{ActionAst, Buc, SimulationWorld, Tile};
use nethacked_types::{Coord, DoorState, ItemClass, Locale};

#[path = "support/object_menus.rs"]
#[allow(dead_code)] // the pile of `object-menus` is not for these tests
mod object_menus;
use object_menus::{hero, new_object, said, show};
#[allow(dead_code)]
#[path = "../../nethacked-sim/tests/all/support/one_hero.rs"]
mod one_hero;

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

fn session(w: SimulationWorld) -> AgentSession {
    AgentSession::new_with_world(w).unwrap()
}

/// `count` objects on the floor at `at`, as C's `mksobj` leaves them: not yet
/// seen up close.
fn lay(w: &mut SimulationWorld, count: u32, kind: K, c: Coord) {
    let id = new_object(w, kind, ItemLocation::Floor(c), Buc::Uncursed, 0);
    let item = &mut w.arena.items[id];
    (item.quantity, item.obj.dknown) = (count, false);
}

/// The hero at (10, 5) on a lit floor, with nothing.
fn floor() -> SimulationWorld {
    let mut w = hero();
    oracle::hero_from_header(&mut w, &oracle::load("farlook"));
    for (x, y) in (2..=18).flat_map(|x| (2..=8).map(move |y| (x, y))) {
        w.level.set_tile(at(x, y), Tile::Room);
    }
    w
}

/// The setup of `farlook.lua`, but for the trees, which no tile of the engine
/// is (M8).
fn stage() -> SimulationWorld {
    let mut w = floor();
    show(&mut w, K::POT_BOOZE, "milky"); // the shuffle of the recording
    w.level.set_tile(at(13, 3), Tile::VWALL);
    let state = DoorState::Closed;
    let trapped = false;
    w.level.set_tile(at(13, 7), Tile::Door { state, trapped });
    w.level.set_tile(at(13, 8), Tile::Stone);
    for (count, kind, x, y) in [
        (3, K::POT_BOOZE, 13, 5),
        (2, K::SCR_FIRE, 14, 5),
        (2, K::RUBY, 15, 5),
        (1, K::SPE_SLEEP, 16, 5),
        (5, K::GOLD_PIECE, 17, 5),
        (2, K::DART, 18, 5),
        (1, K::DAGGER, 13, 3),
        (1, K::DAGGER, 13, 7),
        (1, K::DAGGER, 13, 8),
        (1, K::POT_BOOZE, 11, 6),
    ] {
        lay(&mut w, count, kind, at(x, y));
    }
    w.update_memory();
    w
}

/// The squares the trace looks at, in its order; the trees are `None`.
const LOOKED_AT: [Option<(usize, usize)>; 13] = [
    Some((13, 5)),
    Some((14, 5)),
    Some((15, 5)),
    Some((16, 5)),
    Some((17, 5)),
    Some((18, 5)),
    Some((13, 3)),
    Some((13, 7)),
    None,
    Some((13, 8)),
    None,
    Some((11, 6)),
    Some((13, 4)),
];

/// What C draws and says after each `.` that picks a square. What comes before
/// it is getpos's: its tip and the line for each square that the cursor
/// passes (`auto_describe`), with its draws (F75, M8).
fn looks() -> Vec<(Vec<Draw>, Vec<String>)> {
    let t = oracle::load("farlook");
    let key = |e: &TraceEvent, key| matches!(e, TraceEvent::Cmd(c) if c == key);
    let looks = t.events.split(|e| key(e, "key ;")).skip(1);
    let picked = looks.map(|look| {
        let dot = look.iter().position(|e| key(e, "key .")).unwrap();
        let (mut draws, mut lines) = (Vec::new(), Vec::new());
        for event in &look[dot + 1..] {
            match event {
                TraceEvent::Rng(draw) => draws.push(draw.clone()),
                TraceEvent::Msg(line) => lines.push(line.clone()),
                other => panic!("{other:?}"),
            }
        }
        (draws, lines)
    });
    picked.collect()
}

/// `;` at `c`.
fn glance(s: &mut AgentSession, c: Coord) -> Vec<String> {
    said(s.command(Command::Glance, &[Answer::Position(c)]))
}

/// `/`, then its row for the map, at `c`.
fn what_is(s: &mut AgentSession, c: Coord) -> Vec<String> {
    let answers = [Answer::Menu(vec![0]), Answer::Position(c)];
    said(s.command(Command::WhatIs, &answers))
}

fn json(w: &SimulationWorld) -> serde_json::Value {
    serde_json::to_value(w).unwrap()
}

// C: pager.c do_screen_description, lookat, look_at_object
#[test]
fn the_trace_farlook_is_replayed() {
    let looks = looks();
    assert_eq!(looks.len(), LOOKED_AT.len());
    let drawn = looks.iter().filter(|(draws, _)| !draws.is_empty()).count();
    assert_eq!(drawn, 3, "the potions, the gems and the spellbook");
    for look in [glance, what_is] {
        let mut w = stage();
        for (c, (draws, lines)) in LOOKED_AT.iter().zip(&looks) {
            let Some((x, y)) = *c else { continue };
            w.attach_tape(draws.clone());
            let mut s = session(w);
            // the cursor says the same, with no draw off the tape
            assert_eq!([s.farlook(at(x, y))], lines[..]);
            assert_eq!(s.world().tape_left(), draws.len());
            assert_eq!(look(&mut s, at(x, y)), *lines);
            w = s.world().clone();
            assert_eq!(w.tape_left(), 0, "{lines:?}");
        }
    }
}

/// The hero sees a ring, and nothing that is said of it is the truth: the
/// symbol and the name are those of one random type.
// C: display.h random_obj_to_glyph
#[test]
fn a_hallucinating_hero_is_told_what_she_sees() {
    let mut w = floor();
    let far = at(13, 5);
    lay(&mut w, 1, K::RIN_ADORNMENT, far);
    w.update_memory();
    w.hero.afflictions.transient.hallucinating = 1000;
    let mut s = session(w);
    let (mut symbols, mut names) = (std::collections::BTreeSet::new(), Vec::new());
    for _ in 0..60 {
        let before = json(s.world());
        let cursor = s.farlook(far);
        assert_eq!(cursor, s.farlook(far), "the cursor rests");
        assert!(json(s.world()) == before, "the cursor changes nothing");
        assert_eq!(glance(&mut s, far), [cursor.clone()]);
        assert!(json(s.world())["rng"] != before["rng"], "C makes an object");
        symbols.insert(cursor.chars().next().unwrap());
        names.push(cursor);
    }
    assert!(symbols.len() > 6, "{symbols:?}");
    for line in &names {
        let is_ring = line.starts_with(ItemClass::Ring.symbol());
        // C objects.h:1062: the "meat ring" is a food
        let named_ring = line.ends_with(" ring)") && !line.ends_with(" meat ring)");
        assert_eq!(is_ring, named_ring, "{line}");
    }
}

/// A hero who cannot see herself sees what she stands on.
// C: pager.c lookat, canspotself
#[test]
fn an_unseen_hero_looks_at_what_is_under_her() {
    let mut w = floor();
    let here = at(10, 5);
    lay(&mut w, 1, K::DAGGER, here);
    w.update_memory();
    assert!(session(w.clone()).farlook(here).starts_with('@'));
    w.set_intrinsic(Prop::Invis, FROMOUTSIDE);
    assert!(!w.canspotself());
    w.update_memory();
    assert_eq!(session(w).farlook(here), ")        a weapon (a dagger)");
}

/// A remembered potion is "some potion" too, and the words have their
/// Ukrainian.
#[test]
fn a_remembered_object_is_what_the_map_kept() {
    let mut w = stage();
    w.set_locale(Locale::Uk);
    let stuck = session(w.clone()).farlook(at(13, 3));
    assert!(stuck.ends_with(" (у стіні))"), "{stuck}");
    w.set_locale(Locale::En);
    w.hero.afflictions.transient.blinded = 100;
    let mut s = session(w);
    let before = json(s.world());
    assert_eq!(glance(&mut s, at(13, 5)), ["!        a potion (a potion)"]);
    assert!(json(s.world())["rng"] != before["rng"], "one next_ident");
}

// C: pager.c trap_description; detect.c trapped_door_at, trapped_chest_at
#[test]
fn the_look_tells_a_trapped_door_and_box_that_detection_found() {
    let mut w = hero();
    let (door, floor) = (at(30, 5), at(32, 5));
    let state = DoorState::Closed;
    w.level.set_tile(
        door,
        Tile::Door {
            state,
            trapped: true,
        },
    );
    w.level.doors.push(door);
    w.level.set_tile(floor, Tile::Room);
    let chest = new_object(
        &mut w,
        K::CHEST,
        ItemLocation::Floor(floor),
        Buc::Uncursed,
        0,
    );
    w.arena.items[chest].trapped = true;
    let pid = w.player_id;
    let gold = new_object(
        &mut w,
        K::SCR_GOLD_DETECTION,
        ItemLocation::CarriedBy(pid),
        Buc::Uncursed,
        0,
    );
    w.hero.afflictions.transient.confused = 50;
    let carried = w.arena.items_carried_by(pid);
    let read = carried.iter().position(|id| *id == gold).unwrap();
    w.step_player_action(ActionAst::Read(read));
    w.step_player_action(ActionAst::Answer(Reply::Quit)); // the map is left
    let s = session(w);
    assert!(
        s.farlook(door).contains("trapped door"),
        "{}",
        s.farlook(door)
    );
    assert!(
        s.farlook(floor).contains("trapped chest"),
        "{}",
        s.farlook(floor)
    );
}

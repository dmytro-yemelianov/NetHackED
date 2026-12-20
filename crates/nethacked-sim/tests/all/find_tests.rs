//! M5a V3: what the hero finds when she walks into a monster, attacks or
//! searches (uhitm.c `attack_checks`, `stumble_onto_mimic`, `that_is_a_mimic`;
//! display.c `map_invisible`, `unmap_invisible`; detect.c `mfind0`), against
//! C's traces and C's lines.

use nethacked_arena::{ActorId, MApType};
use nethacked_core::{ActionAst, Reply};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::oracle::{self, replay_turns};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Coord, Direction};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, drop_at, put_hero, room, spawn, HERO};

/// The square east of the hero.
fn east() -> Coord {
    at(HERO.0 + 1, HERO.1)
}

fn said(events: &[GameEvent], text: &str) -> bool {
    let text_of = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(text_of).any(|t| t == text)
}

/// A snake hidden under a dagger east of the hero.
fn hidden_snake(w: &mut SimulationWorld) -> ActorId {
    let dagger = drop_at(w, east(), K::DAGGER);
    let obj = &mut w.arena.items[dagger].obj;
    (obj.known, obj.bknown) = (false, false); // as a new one in C
    let snake = spawn(w, M::SNAKE, east());
    w.arena.actors[snake].mon.mundetected = true;
    snake
}

/// Where the traces of V3 stop, by command, and whose the difference is.
const STOPS: [(&str, usize, &str); 2] = [
    (
        "walk-hidden",
        6,
        "look_here of a hero who steps on objects (F108, M5c card Q1)",
    ),
    (
        "walk-unseen-bump",
        7,
        "look_here of a hero who steps on objects (F108, M5c card Q1)",
    ),
];

#[test]
fn the_traces_of_what_the_hero_finds() {
    for (name, stop, why) in STOPS {
        let report = replay_turns(&oracle::load(name));
        let d = report.difference.as_ref();
        assert_eq!(d.map(|d| d.command), Some(stop), "{name}, {why}: {d:?}");
    }
}

#[test]
fn walking_into_a_mimic_names_it_and_costs_the_turn() {
    let mut w = room();
    let mimic = spawn(&mut w, M::SMALL_MIMIC, east());
    let m = &mut w.arena.actors[mimic].mon;
    (m.m_ap_type, m.mappearance) = (MApType::Object, K::BOULDER.obj_index().c_otyp().into());
    m.msleeping = true;
    let turn = w.scheduler.turn;
    let events = w.step_player_action(ActionAst::Move(Direction::East));
    assert!(
        said(&events, "That boulder is a sleeping small mimic!"),
        "{events:?}"
    );
    assert!(said(&events, "The small mimic wakes up."), "{events:?}");
    assert_eq!(w.arena.actors[mimic].mon.m_ap_type, MApType::Nothing);
    assert_eq!(w.hero_coord(), at(HERO.0, HERO.1));
    assert!(w.scheduler.turn > turn);
}

#[test]
fn an_unseen_monster_leaves_its_mark() {
    let mut w = room();
    let jackal = spawn(&mut w, M::JACKAL, east());
    w.arena.actors[jackal].mon.minvis = true;
    let turn = w.scheduler.turn;
    let events = w.step_player_action(ActionAst::Move(Direction::East));
    assert!(
        said(&events, "Wait!  There's something there you can't see!"),
        "{events:?}"
    );
    assert!(w.level.remembered_unseen.contains(&east()));
    assert_eq!(w.hero_coord(), at(HERO.0, HERO.1));
    assert!(w.scheduler.turn > turn, "the turn is spent");
    // a search finds one she has not marked
    w.level.remembered_unseen.clear();
    let events = w.step_player_action(ActionAst::Search);
    assert!(said(&events, "You feel an unseen monster!"), "{events:?}");
    assert!(w.level.remembered_unseen.contains(&east()));
    // the 'I' is there: the next step is a blow, with no word of it
    let events = w.step_player_action(ActionAst::Move(Direction::East));
    assert!(!said(
        &events,
        "Wait!  There's something there you can't see!"
    ));
}

#[test]
fn searching_finds_a_hidden_monster() {
    let mut w = room();
    let snake = hidden_snake(&mut w);
    let events = w.step_player_action(ActionAst::Search);
    assert!(said(&events, "You find a snake."), "{events:?}");
    assert!(!w.arena.actors[snake].mon.mundetected);
}

#[test]
fn attacking_a_peaceful_asks_first() {
    let mut w = room();
    let gnome = spawn(&mut w, M::GNOME, east());
    w.arena.actors[gnome].is_peaceful = true;
    // the safe_dog swap stands before it on a step or `F`: kicks and
    // polearms ask, which the engine has not
    let mut events = Vec::new();
    assert!(w.attack_checks(gnome, false, &mut events));
    let view = w.pending_question().expect("asked");
    assert_eq!(view.text, "Really attack the gnome?");
    let (turn, hp) = (w.scheduler.turn, w.arena.actors[gnome].hp);
    w.step_player_action(ActionAst::Answer(Reply::No));
    assert!(w.pending_question().is_none());
    assert_eq!((w.scheduler.turn, w.arena.actors[gnome].hp), (turn, hp));
    assert!(w.arena.actors[gnome].is_peaceful);
    // `F` does not ask
    assert!(!w.attack_checks(gnome, true, &mut events));
    assert!(w.pending_question().is_none());
}

#[test]
fn a_hidden_monster_under_an_object_is_named() {
    let mut w = room();
    let snake = hidden_snake(&mut w);
    let events = w.step_player_action(ActionAst::Move(Direction::East));
    assert!(
        said(&events, "Wait!  There's a snake hiding under a dagger!"),
        "{events:?}"
    );
    assert!(!w.arena.actors[snake].mon.mundetected);
    assert_eq!(w.hero_coord(), at(HERO.0, HERO.1));
}

#[test]
fn the_mark_goes_when_nothing_is_there() {
    let mut w = room();
    w.level.remembered_unseen.insert(east());
    let turn = w.scheduler.turn;
    let events = w.step_player_action(ActionAst::Move(Direction::East));
    assert!(said(&events, "You attack thin air."), "{events:?}");
    assert!(!w.level.remembered_unseen.contains(&east()));
    assert_eq!(w.hero_coord(), at(HERO.0, HERO.1));
    assert!(w.scheduler.turn > turn);
    // a search forgets the 'I' of a monster that is gone
    let west = at(HERO.0 - 1, HERO.1);
    w.level.remembered_unseen.insert(west);
    w.step_player_action(ActionAst::Search);
    assert!(!w.level.remembered_unseen.contains(&west));
    // `F` at the stone next to the room
    put_hero(&mut w, at(5, HERO.1));
    let events = w.step_player_action(ActionAst::MeleeAttack(at(4, HERO.1)));
    assert!(
        said(&events, "You harmlessly attack the stone."),
        "{events:?}"
    );
}

/// C domove_attackmon_at (hack.c:1968): a ceiling hider she does not know
/// of is not attacked; she walks under it, and spoteffects (hack.c:3417)
/// has it drop on her or surprise her, then moves it aside.
#[test]
fn the_hero_walks_under_a_ceiling_hider_she_does_not_know_of() {
    for (name, peaceful, line) in [
        (
            "rock piercer",
            false,
            "A rock piercer suddenly drops from the ceiling!",
        ),
        (
            "lurker above",
            false,
            "A lurker above attacks you by surprise!",
        ),
        ("lurker above", true, "You surprise a lurker above!"),
    ] {
        let mut w = room();
        let hider = w.spawn_monster_by_name(name, east()).unwrap();
        let m = &mut w.arena.actors[hider];
        (m.mon.mundetected, m.is_peaceful, m.speed) = (true, peaceful, 0);
        let hp = m.hp;
        let events = w.step_player_action(ActionAst::Move(Direction::East));
        assert!(said(&events, line), "{name}: {events:?}");
        assert_eq!(w.hero_coord(), east(), "{name}");
        let m = &w.arena.actors[hider];
        assert_ne!(m.coord, east(), "{name}: it moves aside");
        assert_eq!(m.hp, hp, "{name}: she does not strike it");
        assert!(!m.mon.mundetected && !m.is_peaceful, "{name}");
    }
}

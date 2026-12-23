//! An object in flight is drawn on the squares C's `tmp_at` shows it on:
//! `bhit` (zap.c), `boomhit`, `m_throw` and the way back of a weapon that
//! returns, and only where the hero sees.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{
    create_item_record, create_monster_record, CharacterConfig, ItemKindId as K, MonsterSpeciesId,
    RoleId,
};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld, COLNO, ROWNO};
use nethacked_types::{Buc, Coord, Direction, Tile};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const ROW: usize = 5;
const HERO: usize = 10;

fn at(x: usize) -> Coord {
    Coord::new_unchecked(x, ROW)
}

/// A strong hero alone at (10,5) in a lit room from (5,1) to (20,9), and a
/// `kind` in her pack.
fn hero_with(kind: K) -> (SimulationWorld, ItemId) {
    let config = CharacterConfig {
        role: RoleId::Valkyrie,
        ..CharacterConfig::default()
    };
    let mut w = one_hero::with(3, config);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, nethacked_sim::ALL_WORN);
    let gone: Vec<_> = w.arena.items.iter().map(|(id, _)| id).collect();
    for id in gone {
        w.arena.destroy_item(id);
    }
    for x in 4..=21 {
        for y in 0..=10 {
            let room = (5..=20).contains(&x) && (1..=9).contains(&y);
            let tile = if room { Tile::Room } else { Tile::Stone };
            w.level.set_tile(Coord::new_unchecked(x, y), tile);
        }
    }
    w.level.lit = Some(vec![vec![true; ROWNO]; COLNO]);
    w.arena.actors[pid].coord = at(HERO);
    w.vision_recalc();
    let item = create_item_record(kind, ItemLocation::CarriedBy(pid), Buc::Uncursed);
    let item = w.arena.spawn_item(item);
    (w, item)
}

fn jackal(w: &mut SimulationWorld, x: usize) -> ActorId {
    let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0);
    let mut mon = create_monster_record(MonsterSpeciesId::JACKAL, at(x), &mut rng);
    (mon.speed, mon.hp, mon.max_hp) = (0, 500, 500);
    w.arena.spawn_actor(mon)
}

/// Throws the only thing she carries east, every draw of the generator `raw`.
fn throw_east(w: &mut SimulationWorld, raw: u64) -> Vec<GameEvent> {
    w.attach_raw(vec![raw; 4096]);
    let events = w.step_player_action(ActionAst::Throw {
        item: 0,
        count: None,
        shotlimit: None,
        dir: Some(Direction::East),
    });
    w.attach_raw(Vec::new());
    events
}

fn drawn(events: &[GameEvent]) -> Vec<Vec<Coord>> {
    let squares = |e: &GameEvent| match e {
        GameEvent::FlightDrawn { squares, .. } => Some(squares.clone()),
        _ => None,
    };
    events.iter().filter_map(squares).collect()
}

fn row(xs: impl Iterator<Item = usize>) -> Vec<Coord> {
    xs.map(at).collect()
}

// C: zap.c bhit
#[test]
fn a_thrown_dagger_is_drawn_from_beside_her_to_where_it_lands() {
    let (mut w, dagger) = hero_with(K::DAGGER);
    let events = throw_east(&mut w, 1);
    let ItemLocation::Floor(end) = w.arena.items[dagger].location else {
        panic!("it lies on the floor");
    };
    assert!(end.x > HERO + 1, "{end:?}");
    assert_eq!(drawn(&events), [row(HERO + 1..=end.x)]);
}

// C: zap.c bhit returns the monster before tmp_at of its square
#[test]
fn a_flight_ends_before_whom_it_meets_and_comes_before_the_blow() {
    let (mut w, _) = hero_with(K::DAGGER);
    jackal(&mut w, 13);
    let events = throw_east(&mut w, 1);
    assert_eq!(drawn(&events), [row(11..=12)]);
    let place = |f: fn(&GameEvent) -> bool| events.iter().position(f);
    let flight = place(|e| matches!(e, GameEvent::FlightDrawn { .. }));
    let blow = place(|e| matches!(e, GameEvent::AttackLanded { .. }));
    assert!(blow.is_some() && flight < blow, "{events:?}");
}

// C: zap.c boomhit
#[test]
fn a_boomerang_is_drawn_round_and_not_on_her_own_square() {
    let (mut w, _) = hero_with(K::BOOMERANG);
    let drawn = drawn(&throw_east(&mut w, 1));
    let [round] = &drawn[..] else {
        panic!("one flight: {drawn:?}");
    };
    assert_eq!((round.len(), round[0]), (9, at(HERO + 1)));
    assert!(!round.contains(&at(HERO)));
    let next_to = |a: &Coord, b: &Coord| a.chebyshev_distance(*b) == 1;
    assert!(round.windows(2).all(|p| next_to(&p[0], &p[1])), "{round:?}");
    assert!(next_to(&round[8], &at(HERO)));
}

// C: dothrow.c throwit, tmp_at(DISP_END, BACKTRACK)
#[test]
fn a_tied_aklys_is_drawn_there_and_back() {
    let (mut w, aklys) = hero_with(K::AKLYS);
    w.set_uwep(Some(aklys));
    let drawn = drawn(&throw_east(&mut w, 1));
    let [out, back] = &drawn[..] else {
        panic!("there and back: {drawn:?}");
    };
    let end = out.last().unwrap().x;
    assert_eq!(*out, row(HERO + 1..=end));
    assert_eq!(*back, row((HERO + 1..end).rev()));
    assert_eq!(w.uwep(), Some(aklys), "it is in her hand again");
}

// C: mthrowu.c m_throw
#[test]
fn a_monsters_dart_is_drawn_up_to_her() {
    let (mut w, dart) = hero_with(K::DART);
    let mon = jackal(&mut w, 15);
    w.arena.items[dart].location = ItemLocation::CarriedBy(mon);
    let mut events = Vec::new();
    w.attach_raw(vec![1; 4096]);
    w.m_throw(mon, at(15), -1, 0, 8, dart, &mut events);
    w.attach_raw(Vec::new());
    assert_eq!(drawn(&events), [row((HERO..15).rev())]);
}

// C: display.c tmp_at (cansee): in the dark she sees only the squares beside her
#[test]
fn a_flight_into_the_dark_is_drawn_while_she_sees_it() {
    let (mut w, dagger) = hero_with(K::DAGGER);
    w.level.lit = Some(vec![vec![false; ROWNO]; COLNO]);
    w.vision_recalc();
    assert_eq!(drawn(&throw_east(&mut w, 1)), [row(11..=11)]);
    let lies = w.arena.items[dagger].location.clone();
    assert!(
        matches!(lies, ItemLocation::Floor(c) if c.x > 11),
        "{lies:?}"
    );
}

// C: display.c tmp_at (cansee)
#[test]
fn a_blind_hero_sees_no_flight() {
    let (mut w, _) = hero_with(K::DAGGER);
    w.hero.afflictions.transient.blinded = 50;
    w.vision_recalc();
    assert_eq!(drawn(&throw_east(&mut w, 1)), Vec::<Vec<Coord>>::new());
}

/// Agents read a step's events: they must not learn what an unknown potion is.
#[test]
fn the_event_does_not_tell_what_flew() {
    let (mut w, _) = hero_with(K::POT_ACID);
    let events = throw_east(&mut w, 1);
    let flight = events
        .iter()
        .find(|e| matches!(e, GameEvent::FlightDrawn { .. }));
    let flight = flight.expect("a flight");
    let GameEvent::FlightDrawn { object, .. } = flight else {
        unreachable!()
    };
    assert!(object.seen().is_some(), "the scene still knows its look");
    let told = format!("{flight:?}{}", serde_json::to_string(flight).unwrap());
    assert!(!told.to_lowercase().contains("acid"), "{told}");
}

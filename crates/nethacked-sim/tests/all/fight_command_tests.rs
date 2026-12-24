//! The `F` command (C hack.c `domove_core` with `context.forcefight`): it
//! attacks the square and never goes there, and what keeps the hero from a
//! step keeps her from it.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::ItemLocation;
use nethacked_data::{create_item_record, ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld};
use nethacked_types::{Coord, COLNO, ROWNO};

use walk::{at, put_hero, room, spawn, HERO};

fn east() -> Coord {
    at(HERO.0 + 1, HERO.1)
}

fn lines(events: &[GameEvent]) -> Vec<&str> {
    let mut said = Vec::new();
    for e in events {
        if let GameEvent::LogMessage { text } = e {
            said.push(text.as_str());
        }
    }
    said
}

/// Where the hero's blows of `events` went.
fn blows(events: &[GameEvent]) -> Vec<Coord> {
    let blow = |e: &GameEvent| match e {
        GameEvent::BlowSwung { at, .. } => Some(*at),
        _ => None,
    };
    events.iter().filter_map(blow).collect()
}

#[test]
fn a_blow_at_nothing_takes_the_turn_and_no_step() {
    let mut w = room();
    let turn = w.scheduler.turn;
    let events = w.step_player_action(ActionAst::MeleeAttack(east()));
    assert!(lines(&events).contains(&"You attack thin air."));
    assert_eq!(blows(&events), [east()]);
    assert_eq!(w.hero_coord(), at(HERO.0, HERO.1));
    assert!(w.scheduler.turn > turn);
}

#[test]
fn a_square_that_is_not_next_to_her_is_not_attacked() {
    let mut w = room();
    let turn = w.scheduler.turn;
    for far in [at(HERO.0, HERO.1), at(HERO.0 + 2, HERO.1)] {
        let events = w.step_player_action(ActionAst::MeleeAttack(far));
        assert!(blows(&events).is_empty() && lines(&events).is_empty());
    }
    assert_eq!(w.scheduler.turn, turn);
}

// C: hack.c impaired_movement
#[test]
fn a_confused_hero_strikes_a_random_way() {
    let mut ways = std::collections::BTreeSet::new();
    let mut w = room();
    for _ in 0..40 {
        w.hero.afflictions.transient.stunned = 100;
        for c in blows(&w.step_player_action(ActionAst::MeleeAttack(east()))) {
            ways.insert((c.x, c.y));
        }
        assert_eq!(w.hero_coord(), at(HERO.0, HERO.1));
    }
    assert!(ways.len() > 4, "{ways:?}");
}

// C: hack.c domove_core, u.uswallow
#[test]
fn an_engulfed_hero_strikes_the_engulfer_whichever_way() {
    let mut w = room();
    let here = w.hero_coord();
    let mon = spawn(&mut w, M::FOG_CLOUD, here);
    w.set_ustuck(Some(mon));
    w.plight.uswallow = true;
    w.plight.uswldtim = 20;
    let hero = &mut w.arena.actors[w.player_id];
    (hero.hp, hero.max_hp) = (200, 200);
    let events = w.step_player_action(ActionAst::MeleeAttack(east()));
    assert_eq!(blows(&events), [here], "{:?}", lines(&events));
    assert!(!lines(&events).contains(&"You attack thin air."));
}

// C: hack.c carrying_too_much
#[test]
fn a_hero_under_too_great_a_load_does_not_strike() {
    let mut w = room();
    for _ in 0..8 {
        let on = ItemLocation::CarriedBy(w.player_id);
        let ball = create_item_record(K::BOULDER, on, Buc::Uncursed);
        w.arena.spawn_item(ball);
    }
    let events = w.step_player_action(ActionAst::MeleeAttack(east()));
    assert!(blows(&events).is_empty(), "{:?}", lines(&events));
}

// C: hack.c move_out_of_bounds, domove_fight_empty: column 0 is not isok
#[test]
fn the_edge_of_the_map_is_an_unknown_obstacle() {
    // no `Coord` is past the last column and rows: her own square stands for it
    let (first, last) = (at(1, 10), at(COLNO - 1, 10));
    let (top, bottom) = (at(20, 0), at(20, ROWNO - 1));
    for (here, to) in [
        (first, at(0, 10)),
        (last, last),
        (top, top),
        (bottom, bottom),
    ] {
        let mut w: SimulationWorld = room();
        put_hero(&mut w, here);
        let turn = w.scheduler.turn;
        let events = w.step_player_action(ActionAst::MeleeAttack(to));
        let said = lines(&events);
        assert!(said[0].ends_with("attack an unknown obstacle."), "{said:?}");
        assert!(w.scheduler.turn > turn);
        assert_eq!(w.hero_coord(), here);
    }
}

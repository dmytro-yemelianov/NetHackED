//! M7c L1: the leash where no trace of the card goes (dog.c `keepdogs`, mhitu.c `gulpmu`).

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/made.rs"]
mod support_made;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use walk::{at, give, room, spawn, HERO};

/// The hero in a room with a little dog at her side, on her leash.
fn with_leashed_dog() -> (SimulationWorld, ActorId, ItemId) {
    let mut w = room();
    let dog = spawn(&mut w, M::LITTLE_DOG, at(HERO.0 + 1, HERO.1));
    w.tamedog(dog, None, false, &mut Vec::new());
    let me = w.player_id;
    let leash = give(&mut w, me, K::LEASH);
    let m = &mut w.arena.actors[dog].mon;
    (m.m_id, m.mleashed) = (77, true);
    w.arena.items[leash].obj.leashmon = 77;
    (w, dog, leash)
}

fn said(events: &[GameEvent], line: &str) -> bool {
    let is = |e: &GameEvent| matches!(e, GameEvent::LogMessage { text } if text == line);
    events.iter().any(is)
}

// C: dog.c keepdogs, stay_behind
#[test]
fn a_leashed_pet_at_its_meal_comes_loose_when_she_goes_down() {
    let (mut w, dog, leash) = with_leashed_dog();
    support_made::stairs_at(&mut w, at(HERO.0, HERO.1), false);
    w.arena.actors[dog].mon.meating = 5;
    let events = w.step_player_action(ActionAst::Descend);
    assert!(
        said(&events, "Its leash suddenly comes loose."),
        "{events:?}"
    );
    assert_eq!(w.arena.items[leash].obj.leashmon, 0);
}

// C: mhitu.c gulpmu, number_leashed
#[test]
fn the_leash_snaps_loose_of_a_hero_who_is_engulfed() {
    let (mut w, dog, leash) = with_leashed_dog();
    spawn(&mut w, M::FOG_CLOUD, at(HERO.0 - 1, HERO.1));
    let mut events = Vec::new();
    for _ in 0..50 {
        events.extend(w.step_menu_requested(ActionAst::Wait));
        if w.plight.uswallow {
            break;
        }
    }
    assert!(said(&events, "The leash snaps loose."), "{events:?}");
    assert_eq!(w.arena.items[leash].obj.leashmon, 0);
    assert!(!w.arena.actors[dog].mon.mleashed);
}

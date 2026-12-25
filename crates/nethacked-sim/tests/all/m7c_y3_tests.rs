//! Card Y3 of M7c: what the markers of M7 still left out of play.

use nethacked_arena::{ActorId, ActorRecord, ItemId};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_sim::{ActionAst, ObjectTimerKind, ObjectTimerTarget, SimulationWorld};
use nethacked_types::{Coord, Direction, Tile};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::pack_hero::{act, hero, lines};
use walk::{at, spawn};

fn has(said: &[String], line: &str) -> bool {
    said.iter().any(|l| l == line)
}

/// The hero under water at (10, 5), with water to her east.
fn under_water() -> SimulationWorld {
    let mut w = hero();
    let here = w.hero_coord();
    assert_eq!(here, at(10, 5));
    for x in 10..13 {
        w.level.set_tile(at(x, 5), Tile::Pool);
    }
    w.plight.uinwater = true;
    w
}

/// One round of `mon`, which takes the hero to be at `guess`.
fn round(w: &mut SimulationWorld, mon: ActorId, guess: (i16, i16)) -> Vec<String> {
    let m = &mut w.arena.actors[mon].mon;
    (m.mux, m.muy) = guess;
    let mut events = Vec::new();
    assert!(!w.mattacku(mon, &mut events));
    lines(&events)
}

// C: mhitu.c mattacku: `Underwater && !is_swimmer(mtmp->data)`
#[test]
fn only_a_swimmer_attacks_the_hero_under_water() {
    let mut w = under_water();
    let jackal = spawn(&mut w, M::JACKAL, at(11, 5));
    let before = w.clone().rn2(1 << 20);
    assert!(round(&mut w, jackal, (10, 5)).is_empty());
    assert_eq!(w.rn2(1 << 20), before, "no roll is made");
}

// C: mhitu.c wildmiss: usubmerged
#[test]
fn an_eel_is_fooled_by_the_water() {
    let mut w = under_water();
    let eel = spawn(&mut w, M::GIANT_EEL, at(11, 5));
    let said = round(&mut w, eel, (10, 4));
    assert_eq!(
        said,
        ["The giant eel is fooled by water reflections and misses!"]
    );
}

// C: apply.c flip_coin: Underwater
#[test]
fn a_coin_flipped_under_water_tumbles_away() {
    let mut w = under_water();
    w.player_gold = 2;
    let flip = ActionAst::Gold(nethacked_sim::GoldUse::Flip);
    let said = act(&mut w, flip);
    assert!(has(&said, "It tumbles away."), "{said:?}");
    assert_eq!(w.player_gold, 1);
}

// C: dothrow.c throw_gold: `u.dz < 0 && !Underwater`
#[test]
fn gold_thrown_up_under_water_does_not_reach_the_ceiling() {
    let mut w = under_water();
    w.player_gold = 5;
    let said = act(
        &mut w,
        ActionAst::Gold(nethacked_sim::GoldUse::Throw {
            count: None,
            dir: Some(Direction::Up),
        }),
    );
    assert!(!said.iter().any(|l| l.contains("ceiling")), "{said:?}");
}

/// The corpse of a dead `species` at `c`, with its timer.
fn corpse(w: &mut SimulationWorld, species: M, c: Coord) -> ItemId {
    let dead = spawn(w, species, c);
    let body = w.make_corpse(dead, &mut Vec::new()).expect("a corpse");
    w.arena.actors.remove(dead);
    body
}

/// The turns to come until `id` revives.
fn revives_in(w: &SimulationWorld, id: ItemId) -> Option<u64> {
    let timer = w.object_timers.entries().iter().find(|t| {
        t.target == ObjectTimerTarget::Active(id) && t.kind == ObjectTimerKind::ReviveMonster
    })?;
    Some(timer.due as u64 - w.scheduler.turn)
}

fn living(w: &SimulationWorld, species: M) -> Option<ActorId> {
    let is = |a: &ActorRecord| w.ruleset.monster_for_actor(a).and_then(|d| d.id) == Some(species);
    let mut all = w.arena.actors.iter();
    all.find(|(_, a)| !a.is_dead && is(a)).map(|(id, _)| id)
}

// C: mkobj.c start_corpse_timeout, do.c revive_mon
#[test]
fn a_rider_rises_from_his_corpse_and_bumps_who_stands_on_it() {
    let mut w = hero();
    let body = corpse(&mut w, M::FAMINE, at(13, 5));
    let due = revives_in(&w, body).expect("a Rider's timer");
    assert!((12..=67).contains(&due), "{due}");
    let newt = spawn(&mut w, M::NEWT, at(13, 5));
    w.scheduler.turn += due - 1;
    let said = act(&mut w, ActionAst::Wait);
    let famine = living(&w, M::FAMINE).expect("he rises");
    assert_eq!(w.arena.actors[famine].coord, at(13, 5));
    assert_ne!(w.arena.actors[newt].coord, at(13, 5));
    let rises = "Famine rises from the dead in a ring of withered crops!";
    assert!(has(&said, rises), "{said:?}");
}

// C: do.c revive_mon: `is_rider(mptr) && rn2(99)`
#[test]
fn a_rider_who_did_not_rise_tries_again() {
    let mut w = hero();
    let body = corpse(&mut w, M::DEATH, at(13, 5));
    let due = revives_in(&w, body).unwrap();
    w.arena.items[body].corpse_no_revive = true;
    w.scheduler.turn += due - 1;
    act(&mut w, ActionAst::Wait);
    assert!(living(&w, M::DEATH).is_none());
    let next = revives_in(&w, body).expect("a next try");
    assert!((3..=67).contains(&next), "{next}");
}

// C: mon.c meatobj, meatcorpse: revive_corpse
#[test]
fn the_corpse_of_a_rider_rises_under_the_monster_that_would_eat_it() {
    for eater in [M::GELATINOUS_CUBE, M::PURPLE_WORM] {
        let mut w = hero();
        corpse(&mut w, M::PESTILENCE, at(13, 5));
        let mon = spawn(&mut w, eater, at(13, 5));
        let mut events = Vec::new();
        let ate = match eater {
            M::PURPLE_WORM => w.meatcorpse(mon, &mut events),
            _ => w.meatobj(mon, &mut events),
        };
        assert_eq!(ate, nethacked_sim::mgear::EatResult::Nothing);
        assert!(living(&w, M::PESTILENCE).is_some(), "{:?}", lines(&events));
        assert!(w.arena.items_at_floor(at(13, 5)).is_empty());
    }
}

// C: invent.c mergable: has_omid
#[test]
fn a_corpse_that_knows_whose_it_is_joins_no_other() {
    let mut w = hero();
    let one = corpse(&mut w, M::NEWT, at(13, 5));
    let other = corpse(&mut w, M::NEWT, at(14, 5));
    w.arena.items[one].enchantment = w.arena.items[other].enchantment; // the sex
    assert!(w.mergable(one, other));
    w.arena.items[one].obj.omid = Some(7);
    assert!(!w.mergable(one, other) && !w.mergable(other, one));
}

//! M7c S1: what a rider meets where no trace of the card goes.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld};
use nethacked_types::{Direction, DoorState, MountState, Tile};
use walk::{at, drop_at, give, grant, room, spawn, HERO};

/// The hero on her saddled pony, and the saddle.
fn rider() -> (SimulationWorld, ActorId, ItemId) {
    let mut w = room();
    let pony = spawn(&mut w, M::PONY, at(HERO.0, HERO.1));
    w.tamedog(pony, None, false, &mut Vec::new());
    let saddle = give(&mut w, pony, K::SADDLE);
    w.arena.items[saddle].obj.owornmask = WornMask::W_SADDLE.bits();
    w.arena.actors[pony].mon.misc_worn_check |= WornMask::W_SADDLE.bits();
    w.hero.mount = Some(MountState { steed_id: pony });
    (w, pony, saddle)
}

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    let text = |e| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    w.step_player_action(action)
        .into_iter()
        .filter_map(text)
        .collect()
}

// C: read.c seffect_remove_curse
#[test]
fn remove_curse_reaches_the_saddle() {
    let (mut w, _, saddle) = rider();
    w.arena.items[saddle].buc = Buc::Cursed;
    let me = w.player_id;
    give(&mut w, me, K::SCR_REMOVE_CURSE);
    let said = act(&mut w, ActionAst::Read(0));
    assert!(
        said.iter().any(|l| l.ends_with("saddle glows amber.")),
        "{said:?}"
    );
    assert_eq!(w.arena.items[saddle].buc, Buc::Uncursed);
    assert!(w.arena.items[saddle].obj.bknown);
}

// C: trap.c float_up
#[test]
fn a_hero_who_floats_leaves_her_pony_below() {
    let (mut w, pony, _) = rider();
    let me = w.player_id;
    let potion = give(&mut w, me, K::POT_LEVITATION);
    w.arena.items[potion].buc = Buc::Uncursed;
    let said = act(&mut w, ActionAst::Quaff(Some(0)));
    let stays = |l: &String| l == "You cannot stay on the saddled pony.";
    assert!(said.iter().any(stays), "{said:?}");
    assert_eq!(w.hero.mount, None);
    assert_ne!(w.arena.actors[pony].coord, w.hero_coord());
}

// C: hack.c test_move
#[test]
fn a_fumbling_rider_does_not_bump_into_the_door() {
    let (mut w, ..) = rider();
    grant(&mut w, Prop::Fumbling);
    let door = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(at(HERO.0 + 1, HERO.1), door);
    let said = act(&mut w, ActionAst::Move(Direction::East));
    let line = "You can't lead your pony through that closed door.";
    assert_eq!(said.first().map(String::as_str), Some(line), "{said:?}");
}

// C: do.c boulder_hits_pool
#[test]
fn the_steed_pushes_the_boulder_into_the_water() {
    let mut pushed = false;
    for seed in 0..20 {
        let (mut w, ..) = rider();
        one_hero::dice(&mut w, seed);
        let boulder = drop_at(&mut w, at(HERO.0 + 1, HERO.1), K::BOULDER);
        w.level.set_tile(at(HERO.0 + 2, HERO.1), Tile::Moat);
        let said = act(&mut w, ActionAst::Move(Direction::East));
        assert!(!w.arena.items.contains_key(boulder), "{said:?}");
        pushed |= said
            .iter()
            .any(|l| l == "Your pony pushes the boulder into the moat.");
    }
    assert!(pushed);
}

// C: steed.c landing_spot, dismount_steed
#[test]
fn a_rider_steps_down_beside_her_steed_and_mounts_it_no_more_without_a_saddle() {
    let (mut w, pony, saddle) = rider();
    act(&mut w, ActionAst::Ride(None));
    assert_eq!(w.hero.mount, None);
    let (here, steed) = (w.hero_coord(), w.arena.actors[pony].coord);
    assert_eq!(steed, at(HERO.0, HERO.1));
    assert_eq!(here.chebyshev_distance(steed), 1);
    w.arena.set_location(saddle, ItemLocation::Limbo);
    let mut ways = Direction::all_compass().into_iter();
    let to = ways.find(|d| here.step(*d) == Some(steed));
    let said = act(&mut w, ActionAst::Ride(to));
    assert!(
        said.iter().any(|l| l.contains("is not saddled")),
        "{said:?}"
    );
    assert_eq!(w.hero.mount, None);
}

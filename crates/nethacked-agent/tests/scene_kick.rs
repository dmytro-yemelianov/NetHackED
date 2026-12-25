//! The hero's kick is told once, at the square kicked, before what it does there.

use nethacked_agent::scene::SceneTracker;
use nethacked_agent::AgentSession;
use nethacked_arena::ItemLocation;
use nethacked_data::{create_item_record, ItemKindId as K, WornMask};
use nethacked_scene::{check_pair, Effect, Pos};
use nethacked_sim::ActionAst;
use nethacked_types::{Buc, Coord, Tile};

/// The effects of a kick east from (40, 10), at open floor with `there` on it.
fn kicked(there: Option<K>, boots: Option<K>, foe: bool) -> Vec<Effect> {
    let mut session = AgentSession::new(45).unwrap();
    let w = session.world_mut();
    let (me, hero) = (w.player_id, Coord::new(40, 10).unwrap());
    w.arena.actors[me].coord = hero;
    w.arena.actors.retain(|id, _| id == me);
    for (x, y) in (38..=50).flat_map(|x| (8..=12).map(move |y| (x, y))) {
        let c = Coord::new(x, y).unwrap();
        w.level.set_tile(c, Tile::Room);
        for id in w.arena.items_at_floor(c) {
            w.arena.destroy_item(id);
        }
    }
    let east = Coord::new(41, 10).unwrap();
    if let Some(kind) = there {
        let item = create_item_record(kind, ItemLocation::Floor(east), Buc::Uncursed);
        w.arena.spawn_item(item);
    }
    if let Some(kind) = boots {
        let item = create_item_record(kind, ItemLocation::CarriedBy(me), Buc::Uncursed);
        let item = w.arena.spawn_item(item);
        w.setworn(Some(item), WornMask::W_ARMF);
    }
    if foe {
        let foe = w.spawn_monster_by_name("giant beetle", east).unwrap();
        w.arena.actors[foe].mon.mcanmove = false;
        w.arena.actors[foe].mon.msleeping = true;
    }
    w.vision_recalc();
    w.update_memory();
    let mut tracker = SceneTracker::new();
    let before = tracker.translate_session(&session, &[], &[]);
    session.step(ActionAst::Kick(east)).unwrap();
    let after = tracker.translate_session(&session, &[], &[]);
    assert_eq!(after.check(), Ok(()));
    assert_eq!(check_pair(&before, &after), Ok(()));
    after.effects
}

#[test]
fn a_kick_at_nothing_is_a_kick() {
    let at = Pos::new(41, 10);
    assert_eq!(
        kicked(None, None, false),
        [Effect::Kick { at, boots: None }]
    );
}

#[test]
fn what_is_kicked_flies_after_the_kick() {
    let effects = kicked(Some(K::DAGGER), Some(K::HIGH_BOOTS), false);
    let [Effect::Kick { at, boots }, Effect::Flight { look, .. }] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(*at, Pos::new(41, 10));
    // jackboots are high boots' name before she knows them
    let boots = &boots.as_ref().expect("she wears them").key;
    assert!(boots.contains("boots"), "{boots}");
    assert_eq!(look.key, "obj:weapon:dagger");
}

#[test]
fn a_blow_of_the_foot_is_a_strike_after_the_kick() {
    let at = Pos::new(41, 10);
    let kick = Effect::Kick { at, boots: None };
    let lethal = false;
    assert_eq!(
        kicked(None, None, true),
        [kick, Effect::Strike { at, lethal }]
    );
}

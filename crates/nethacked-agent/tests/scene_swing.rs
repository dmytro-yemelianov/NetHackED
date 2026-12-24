//! The hero's blow is told before what it did, a miss as a blow alone.

use nethacked_agent::scene::SceneTracker;
use nethacked_agent::AgentSession;
use nethacked_scene::{check_pair, Effect, Pos};
use nethacked_sim::ActionAst;
use nethacked_types::{Coord, Tile};

/// The hero's effects of `F` east from (40, 10), at a sleeping beetle there or at nothing.
fn struck(seed: u64, foe: bool) -> Vec<Effect> {
    let mut session = AgentSession::new(seed).unwrap();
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
    if foe {
        let foe = w.spawn_monster_by_name("giant beetle", east).unwrap();
        w.arena.actors[foe].mon.mcanmove = false;
        w.arena.actors[foe].mon.msleeping = true;
    }
    w.vision_recalc();
    w.update_memory();
    let mut tracker = SceneTracker::new();
    let before = tracker.translate_session(&session, &[], &[]);
    session.step(ActionAst::MeleeAttack(east)).unwrap();
    let after = tracker.translate_session(&session, &[], &[]);
    assert_eq!(after.check(), Ok(()));
    assert_eq!(check_pair(&before, &after), Ok(()));
    after.effects
}

const EAST: Pos = Pos { x: 41, y: 10 };
const SWING: Effect = Effect::Swing {
    at: EAST,
    off: false,
};

#[test]
fn a_blow_at_thin_air_is_a_blow() {
    assert_eq!(struck(42, false), [SWING]);
}

#[test]
fn a_blow_is_told_whether_it_hits_or_misses() {
    let (mut hits, mut misses) = (0, 0);
    for seed in 0..12 {
        match &struck(seed, true)[..] {
            [first, Effect::Strike { at: EAST, .. }] if *first == SWING => hits += 1,
            [first] if *first == SWING => misses += 1,
            other => panic!("{seed}: {other:?}"),
        }
    }
    assert!(hits > 0 && misses > 0, "{hits} {misses}");
}

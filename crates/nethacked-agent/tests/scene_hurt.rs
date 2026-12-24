//! What hurts the hero without a creature's blow is told too, after what brought it.

use nethacked_agent::scene::SceneTracker;
use nethacked_agent::AgentSession;
use nethacked_arena::ItemLocation;
use nethacked_data::ItemKindId as K;
use nethacked_scene::{Effect, Pos};
use nethacked_sim::{ActionAst, Buc};
use nethacked_types::{Coord, Direction, Tile, TrapRecord, TrapType};

const HERO: Pos = Pos { x: 40, y: 10 };

/// The hero at (40, 10) in a dark empty hall, with nobody else on the level.
fn hall(seed: u64) -> AgentSession {
    let mut session = AgentSession::new(seed).unwrap();
    let w = session.world_mut();
    let me = w.player_id;
    w.arena.actors[me].coord = Coord::new(40, 10).unwrap();
    w.arena.actors[me].hp = 200;
    w.arena.actors[me].max_hp = 200;
    w.arena.actors.retain(|id, _| id == me);
    for (x, y) in (30..=50).flat_map(|x| (7..=13).map(move |y| (x, y))) {
        let c = Coord::new(x, y).unwrap();
        w.level.set_tile(c, Tile::Room);
        for id in w.arena.items_at_floor(c) {
            w.arena.destroy_item(id);
        }
    }
    session
}

/// The effects of the first turn in which `foe`, six squares east, does something to be seen. It
/// has nine darts.
fn shot_by(foe: &str, seed: u64) -> Vec<Effect> {
    let mut session = hall(seed);
    let w = session.world_mut();
    let id = w
        .spawn_monster_by_name(foe, Coord::new(46, 10).unwrap())
        .unwrap();
    w.arena.actors[id].mon.msleeping = false;
    let pack = ItemLocation::CarriedBy(id);
    let mut darts = w
        .ruleset
        .create_item_record_by_id(K::DART, pack, Buc::Uncursed)
        .unwrap();
    darts.quantity = 9;
    w.arena.spawn_item(darts);
    w.vision_recalc();
    w.update_memory();
    let mut tracker = SceneTracker::new();
    tracker.translate_session(&session, &[], &[]);
    let west = Coord::new(39, 10).unwrap();
    for _ in 0..12 {
        if session.step(ActionAst::MeleeAttack(west)).is_err() {
            break;
        }
        let after = tracker.translate_session(&session, &[], &[]);
        assert_eq!(after.check(), Ok(()));
        let theirs = |e: &&Effect| !matches!(e, Effect::Swing { .. });
        let effects: Vec<Effect> = after.effects.iter().filter(theirs).cloned().collect();
        if !effects.is_empty() {
            return effects;
        }
    }
    Vec::new()
}

fn felt(e: &Effect) -> bool {
    matches!(e, Effect::Strike { at: HERO, .. })
}

#[test]
fn a_missile_that_hits_her_comes_all_the_way() {
    let (mut hits, mut misses) = (0, 0);
    for seed in 0..24 {
        let effects = shot_by("hill orc", seed);
        for (i, e) in effects.iter().enumerate() {
            let Effect::Flight { path, .. } = e else {
                continue;
            };
            if effects.get(i + 1).is_some_and(felt) {
                assert_eq!(path.last(), Some(&HERO), "{seed}: {path:?}");
                assert!(path[path.len() - 2].x > HERO.x, "{seed}: {path:?}");
                hits += 1;
            } else {
                misses += 1;
            }
        }
    }
    assert!(hits > 0 && misses > 0, "{hits} {misses}");
}

#[test]
fn a_breath_is_told_before_what_it_does() {
    let mut hits = 0;
    for seed in 0..60 {
        let effects = shot_by("red dragon", seed);
        let Some(hurt) = effects.iter().position(felt) else {
            continue;
        };
        // She may see only parts of the ray: the one that passes her is told right before.
        let passed = |e: &Effect| matches!(e, Effect::Beam { path, .. } if path.contains(&HERO));
        if effects.iter().any(passed) {
            assert!(
                effects[..hurt].last().is_some_and(passed),
                "{seed}: {effects:?}"
            );
            hits += 1;
        }
    }
    assert!(hits > 0);
}

/// A trap's dart flies from nowhere C shows: it is felt, and nothing is told before it.
#[test]
fn a_trap_that_hurts_is_felt() {
    let mut hits = 0;
    for seed in 0..12 {
        let mut session = hall(seed);
        let w = session.world_mut();
        let east = Coord::new(41, 10).unwrap();
        w.level
            .traps
            .insert(east, TrapRecord::new(TrapType::Arrow, east));
        w.vision_recalc();
        w.update_memory();
        let mut tracker = SceneTracker::new();
        tracker.translate_session(&session, &[], &[]);
        session.step(ActionAst::Move(Direction::East)).unwrap();
        let after = tracker.translate_session(&session, &[], &[]);
        let there = Pos { x: 41, y: 10 };
        if let Some(Effect::Strike { at, lethal: false }) = after.effects.last() {
            assert_eq!(*at, there);
            hits += 1;
        }
    }
    assert!(hits > 0);
}

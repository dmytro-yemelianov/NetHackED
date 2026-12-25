//! A creature's blow is told before what it did, a miss as a blow alone.

use nethacked_agent::scene::SceneTracker;
use nethacked_agent::AgentSession;
use nethacked_scene::{check_pair, Effect, Pos};
use nethacked_sim::ActionAst;
use nethacked_types::{Coord, Tile};

const HERO: Pos = Pos { x: 40, y: 10 };

/// What `foe` at her east does in the first turn it does anything, and its track. The hero at
/// (40, 10) strikes west at nothing meanwhile: her own blows are left out. `unseen` blinds
/// it, and it guesses where she is.
fn bitten(name: &str, seed: u64, unseen: bool) -> (Vec<Effect>, Option<u32>) {
    let mut session = AgentSession::new(seed).unwrap();
    let w = session.world_mut();
    let (me, hero) = (w.player_id, Coord::new(40, 10).unwrap());
    w.arena.actors[me].coord = hero;
    w.arena.actors.retain(|id, _| id == me);
    for (x, y) in (36..=44).flat_map(|x| (7..=13).map(move |y| (x, y))) {
        let c = Coord::new(x, y).unwrap();
        w.level.set_tile(c, Tile::Room);
        for id in w.arena.items_at_floor(c) {
            w.arena.destroy_item(id);
        }
    }
    let east = Coord::new(41, 10).unwrap();
    let foe = w.spawn_monster_by_name(name, east).unwrap();
    w.arena.actors[foe].mon.mcansee = !unseen;
    w.vision_recalc();
    w.update_memory();
    w.arena.actors[foe].mon.msleeping = false;
    let mut tracker = SceneTracker::new();
    let mut last = tracker.translate_session(&session, &[], &[]);
    let west = Coord::new(39, 10).unwrap();
    // It may have to get its movement first.
    for _ in 0..4 {
        session.step(ActionAst::MeleeAttack(west)).unwrap();
        let after = tracker.translate_session(&session, &[], &[]);
        assert_eq!(after.check(), Ok(()));
        assert_eq!(check_pair(&last, &after), Ok(()));
        let theirs = |e: &&Effect| !matches!(e, Effect::Swing { .. });
        let effects: Vec<Effect> = after.effects.iter().filter(theirs).cloned().collect();
        if !effects.is_empty() {
            return (effects, after.creatures.first().and_then(|c| c.track));
        }
        last = after;
    }
    (Vec::new(), None)
}

#[test]
fn a_bite_is_told_whether_it_hurts_or_misses() {
    let (mut hits, mut misses) = (0, 0);
    for seed in 0..16 {
        let (effects, track) = bitten("jackal", seed, false);
        for (i, e) in effects.iter().enumerate() {
            match e {
                Effect::Lunge { track: t, at: HERO } if Some(*t) == track => {
                    match effects.get(i + 1) {
                        Some(Effect::Strike { at: HERO, .. }) => hits += 1,
                        _ => misses += 1,
                    }
                }
                Effect::Strike { at: HERO, .. } if i > 0 => {}
                other => panic!("{seed}: {other:?}"),
            }
        }
    }
    assert!(hits > 0 && misses > 0, "{hits} {misses}");
}

/// One that does not see her may strike at a square beside her, where nothing is hurt.
#[test]
fn a_blow_at_the_wrong_square_is_told_there() {
    let wide = (0..40).flat_map(|seed| bitten("jackal", seed, true).0);
    let wide = wide.filter(|e| matches!(e, Effect::Lunge { at, .. } if *at != HERO));
    assert!(wide.count() > 0);
}

/// What a sting's poison takes is part of the sting: she is hurt once, and not before it.
#[test]
fn a_poisoned_sting_is_one_blow() {
    let mut hits = 0;
    for seed in 0..60 {
        let (effects, _) = bitten("killer bee", seed, false);
        for (i, e) in effects.iter().enumerate() {
            if matches!(e, Effect::Strike { at: HERO, .. }) {
                let before = i.checked_sub(1).map(|i| &effects[i]);
                let lunge = matches!(before, Some(Effect::Lunge { at: HERO, .. }));
                assert!(lunge, "{seed}: {effects:?}");
                hits += 1;
            }
        }
    }
    assert!(hits > 0);
}

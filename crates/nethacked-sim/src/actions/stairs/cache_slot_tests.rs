use super::*;
use nethacked_data::ItemKindId;
use nethacked_types::{Buc, Coord};

/// A level the hero left comes back through `spawn_actor`/`spawn_item`, so a
/// save taken while it is cached must not change any handle it gets, nor the
/// handles handed out after it.
#[test]
fn a_save_while_a_level_is_cached_keeps_every_later_handle() {
    let mut world = SimulationWorld::new_with_seed(7);
    let at = |x| ItemLocation::Floor(Coord::new(x, 4).unwrap());
    let items: Vec<_> = (0..6)
        .map(|n| {
            let item = world
                .ruleset
                .create_item_record_by_id(ItemKindId::BOULDER, at(3 + n), Buc::Uncursed)
                .unwrap();
            world.arena.spawn_item(item)
        })
        .collect();
    let hero = world.arena.actors[world.player_id].clone();
    let actors: Vec<_> = (0..6)
        .map(|n| {
            let mut actor = hero.clone();
            actor.is_player = false;
            actor.coord = Coord::new(10 + n, 6).unwrap();
            world.arena.spawn_actor(actor)
        })
        .collect();
    // Free slots in a mixed order, so that neither ascending nor descending reuse matches.
    for n in [4, 1, 3] {
        world.arena.destroy_item(items[n]);
        world.arena.destroy_actor(actors[n]);
    }
    world.pack_current_level(&[]);
    let save = world.to_save_json().unwrap();
    let mut loaded =
        SimulationWorld::from_save_json(&save, world.ruleset.clone(), &world.ruleset_ref).unwrap();
    assert_eq!(world.arena.items.len(), loaded.arena.items.len());
    for w in [&mut world, &mut loaded] {
        w.unpack_or_generate_level(w.current_branch, w.depth);
    }
    assert!(world.arena.items.keys().eq(loaded.arena.items.keys()));
    assert!(world.arena.actors.keys().eq(loaded.arena.actors.keys()));
    let spawn = |w: &mut SimulationWorld| {
        let item = w
            .ruleset
            .create_item_record_by_id(ItemKindId::BOULDER, at(1), Buc::Uncursed)
            .unwrap();
        (w.arena.spawn_item(item), w.arena.spawn_actor(hero.clone()))
    };
    assert_eq!(spawn(&mut world), spawn(&mut loaded));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&world.to_save_json().unwrap()).unwrap(),
        serde_json::from_str::<serde_json::Value>(&loaded.to_save_json().unwrap()).unwrap()
    );
}

// C: region.c:750 save_regions, "region-tmstamp" is svm.moves
#[test]
fn a_left_level_knows_when_she_left_it() {
    let mut world = SimulationWorld::new_with_seed(7);
    world.scheduler.turn = 77;
    world.pack_current_level(&[]);
    let save = world.to_save_json().unwrap();
    let loaded =
        SimulationWorld::from_save_json(&save, world.ruleset.clone(), &world.ruleset_ref).unwrap();
    assert_eq!(loaded.stored_levels[0].1.tmstamp, 77);
}

// C: save.c save_adjust_levelflags; restore.c rest_adjust_levelflags
#[test]
fn the_stasis_of_a_level_stands_still_while_she_is_away() {
    let mut world = SimulationWorld::new_with_seed(7);
    let (branch, depth) = (world.current_branch, world.depth);
    world.scheduler.turn = 1002;
    world.level.flags.stasis_until = 1025;
    world.pack_current_level(&[]);
    world.scheduler.turn = 1100;
    world.unpack_or_generate_level(branch, depth);
    assert_eq!(world.level.flags.stasis_until, 1123);
}

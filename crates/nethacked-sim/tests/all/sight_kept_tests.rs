//! The view kept while the stored one is stale: it is not part of the game,
//! and what its readers get follows every input of a view.

use nethacked_dungeon::DungeonLevel;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Coord, Direction, Tile, COLNO, ROWNO};

/// C `couldsee` and `cansee` of each square.
fn seen(world: &SimulationWorld) -> Vec<(bool, bool)> {
    let squares = (0..ROWNO).flat_map(|y| (0..COLNO).map(move |x| Coord::new_unchecked(x, y)));
    squares
        .map(|c| (world.couldsee(c), world.cansee(c)))
        .collect()
}

/// The same from a view computed now.
fn computed(world: &SimulationWorld) -> Vec<(bool, bool)> {
    let view = world.view_from_here();
    let squares = (0..ROWNO).flat_map(|y| (0..COLNO).map(move |x| Coord::new_unchecked(x, y)));
    squares
        .map(|c| (view.couldsee.contains(c), view.cansee.contains(c)))
        .collect()
}

/// A world whose stored view is stale, so that every reader takes the kept one.
fn stale(seed: u64) -> SimulationWorld {
    let mut world = SimulationWorld::new_with_character(seed, Default::default());
    world.vision = Default::default();
    world
}

#[test]
fn a_loaded_game_and_a_clone_see_as_the_original() {
    let mut world = SimulationWorld::new_with_character(11, Default::default());
    for dir in Direction::all_compass().into_iter().cycle().take(40) {
        world.step_player_action(ActionAst::Move(dir));
    }
    let original = seen(&world);
    assert_eq!(seen(&world.clone()), original);
    let json = world.to_save_json().unwrap();
    let loaded =
        SimulationWorld::from_save_json(&json, world.ruleset.clone(), &world.ruleset_ref).unwrap();
    assert_eq!(seen(&loaded), original);
}

type Change = (&'static str, fn(&mut SimulationWorld, Coord));

/// Each change is made after a read, so the view of before it is kept.
#[test]
fn the_kept_view_follows_the_terrain_and_the_light() {
    let mut world = stale(11);
    let hero = world.arena.actors[world.player_id].coord;
    let beside = Coord::new_unchecked(hero.x + 1, hero.y);
    let changes: [Change; 6] = [
        ("a wall goes up", |w, beside| {
            w.level.set_tile(beside, Tile::Wall { horizontal: false })
        }),
        ("the light goes out", |w, _| {
            for c in (0..COLNO).flat_map(|x| (0..ROWNO).map(move |y| (x, y))) {
                w.level.set_lit(Coord::new_unchecked(c.0, c.1), false);
            }
        }),
        ("a square is lit by hand", |w, beside| {
            w.level.lit.as_mut().unwrap()[beside.x][beside.y] = true;
        }),
        ("the rooms decide again, and are dark", |w, _| {
            w.level.lit = None;
            w.level.rooms.iter_mut().for_each(|r| r.is_dark = true);
        }),
        ("the level is dark", |w, _| w.level.is_dark = true),
        ("another level takes its place", |w, _| {
            w.level = DungeonLevel::new_solid(Tile::Room)
        }),
    ];
    let mut before = seen(&world);
    assert_eq!(before, computed(&world));
    let mut changed = 0;
    for (what, change) in changes {
        change(&mut world, beside);
        world.vision = Default::default();
        let after = seen(&world);
        assert_eq!(after, computed(&world), "{what}");
        changed += usize::from(after != before);
        before = after;
    }
    assert!(changed >= 3, "only {changed} of the changes showed");
}

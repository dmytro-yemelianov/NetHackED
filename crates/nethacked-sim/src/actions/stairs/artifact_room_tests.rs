//! An object of a room may be an artifact (C `mksobj_init`, `mk_artifact`).

use super::room_item_tests::{fill, one_square, roll_of};
use super::*;
use nethacked_data::ItemKindId;
use nethacked_types::Tile;
use std::collections::BTreeSet;

// C: mkobj.c mksobj_init (a weapon: !rn2(20 + 10 * nartifacts))
#[test]
fn a_room_draws_the_artifact_before_its_next_object() {
    let mut w = one_square(Tile::Room);
    w.scheduler.turn = 250;
    let sword = roll_of(&w, ItemKindId::LONG_SWORD);
    let draws = [
        ("rnd", 100, 1),
        ("rnd", 1002, sword),
        ("rnd", 2, 1),
        ("rn2", 11, 1),
        ("rn2", 10, 1),
        ("rn2", 10, 1),
        ("rn2", 20, 0), // an artifact,
        ("rn2", 5, 1),  // one of five
        ("rn2", 5, 1),  // no more objects
    ];
    fill(&mut w, BranchId::DungeonsOfDoom, &draws);
    let history = BTreeSet::from(["ART_FIRE_BRAND".to_owned()]);
    assert_eq!(w.arena.artifact_history, history);
    let item = w.arena.items.values().next().expect("the sword");
    assert_eq!(item.artifact_id.as_deref(), Some("ART_FIRE_BRAND"));
    assert_eq!(item.obj.age, 0, "artifact.c:385: not the turn");
}

// C: mkobj.c mksobj_init (the poison before the artifact)
#[test]
fn poison_draw_precedes_artifact_chance_even_without_candidates() {
    let mut w = one_square(Tile::Room);
    let draws = [
        ("rnd", 100, 1),
        ("rnd", 1002, 1),
        ("rnd", 2, 1),
        ("rn2", 6, 0),
        ("rn2", 11, 0),
        ("rne", 3, 1),
        ("rn2", 2, 1),
        ("rn2", 100, 0),
        ("rn2", 20, 0), // an artifact, but no arrow is one
        ("rn2", 100, 1),
        ("rn2", 80, 1),
        ("rn2", 80, 1),
        ("rn2", 1000, 1),
        ("rn2", 5, 1),
    ];
    fill(&mut w, BranchId::DungeonsOfDoom, &draws);
    assert!(w.arena.artifact_history.is_empty());
    let item = w.arena.items.values().next().expect("the arrows");
    assert!(item.poisoned && item.artifact_id.is_none());
    assert_eq!(item.quantity, 6);
}

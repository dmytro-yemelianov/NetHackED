//! The order of a pile (card X4): newest first, by chain number.

use super::*;
use nethacked_types::{Coord, ItemClass};

/// A plain record at `location`.
fn plain(name: &str, class: ItemClass, weight: u32, location: ItemLocation) -> ItemRecord {
    super::tests::plain(name, class, weight, location)
}

fn spot() -> Coord {
    Coord::new(10, 10).unwrap()
}

#[test]
fn a_pile_runs_newest_first_over_a_reused_slot() {
    let mut arena = EntityArena::new();
    let at = ItemLocation::Floor(spot());
    let a = arena.spawn_item(plain("dagger", ItemClass::Weapon, 10, at.clone()));
    let b = arena.spawn_item(plain("arrow", ItemClass::Weapon, 1, at.clone()));
    assert_eq!(arena.items_at_floor(spot()), vec![b, a]);
    arena.destroy_item(a);
    let c = arena.spawn_item(plain("axe", ItemClass::Weapon, 60, at));
    // `c` has the freed, lower slot, and is newest all the same
    assert_eq!(arena.items_at_floor(spot()), vec![c, b]);
    // moving it away and back gives it a new number
    arena.set_location(b, ItemLocation::Limbo);
    arena.set_location(b, ItemLocation::Floor(spot()));
    assert_eq!(arena.items_at_floor(spot()), vec![b, c]);
}

#[test]
fn equal_numbers_keep_the_later_slot_on_top() {
    let mut arena = EntityArena::new();
    let at = ItemLocation::Floor(spot());
    let a = arena.spawn_item(plain("dagger", ItemClass::Weapon, 10, at.clone()));
    let b = arena.spawn_item(plain("arrow", ItemClass::Weapon, 1, at));
    arena.items[a].link = 0;
    arena.items[b].link = 0;
    assert_eq!(arena.items_at_floor(spot()), vec![b, a]);
}

#[test]
fn boulders_stay_above_a_placed_object() {
    let mut arena = EntityArena::new();
    let at = ItemLocation::Floor(spot());
    let under = arena.spawn_item(plain("dagger", ItemClass::Weapon, 10, at.clone()));
    let b1 = arena.spawn_item(boulder("boulder", at.clone()));
    let b2 = arena.spawn_item(boulder("boulder", at.clone()));
    let c = arena.spawn_item(plain("arrow", ItemClass::Weapon, 1, at));
    assert_eq!(arena.items_at_floor(spot()), vec![b2, b1, c, under]);
}

/// A record of C's `BOULDER` kind under any name.
fn boulder(name: &str, at: ItemLocation) -> ItemRecord {
    let mut item = plain(name, ItemClass::Rock, 6000, at);
    item.definition = Some(ItemDefinition::Vanilla("BOULDER".into()));
    item
}

#[test]
fn a_boulder_is_the_kind_not_the_name() {
    let mut arena = EntityArena::new();
    let at = ItemLocation::Floor(spot());
    let under = arena.spawn_item(plain("dagger", ItemClass::Weapon, 10, at.clone()));
    // renamed boulder stays on top; an item only named "boulder" does not
    let big = arena.spawn_item(boulder("big rock", at.clone()));
    let fake = arena.spawn_item(plain("boulder", ItemClass::Rock, 10, at.clone()));
    let c = arena.spawn_item(plain("arrow", ItemClass::Weapon, 1, at));
    assert_eq!(arena.items_at_floor(spot()), vec![big, c, fake, under]);
}

#[test]
fn a_load_never_leaves_the_counter_behind() {
    let mut arena = EntityArena::new();
    let at = ItemLocation::Floor(spot());
    let a = arena.spawn_item(plain("dagger", ItemClass::Weapon, 10, at.clone()));
    let mut v = serde_json::to_value(&arena).unwrap();
    v.as_object_mut().unwrap().remove("next_link");
    let mut back: EntityArena = serde_json::from_value(v).unwrap();
    assert!(back.next_link >= back.items[a].link);
    let b = back.spawn_item(plain("arrow", ItemClass::Weapon, 1, at));
    assert!(back.items[b].link > back.items[a].link);
}

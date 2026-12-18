//! Card X4: the order of a pile. C keeps each floor pile, each container and
//! the pack as a chain, newest first (mkobj.c place_object, add_to_container;
//! invent.c addinv_core0). The arena lists them in that order.

#[path = "support/stacks.rs"]
mod stacks;

use nethacked_arena::{EntityArena, ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_sim::{ActionAst, SimulationWorld};
use stacks::{act, carry, floor, hero, HERE};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// The slot of a key: its debug form is `ItemId(<slot>v<version>)`.
fn slot(id: ItemId) -> String {
    format!("{id:?}").split('v').next().unwrap().to_string()
}

/// An empty pack and an arena whose slots are given out in ascending order.
fn fresh() -> SimulationWorld {
    let mut w = hero();
    w.arena.items = Default::default();
    w
}

fn pile(w: &SimulationWorld) -> Vec<ItemId> {
    w.arena.items_at_floor(HERE)
}

#[test]
fn the_newest_object_is_on_top() {
    let mut w = fresh();
    let a = floor(&mut w, K::DAGGER, 1, HERE);
    let b = floor(&mut w, K::FOOD_RATION, 1, HERE);
    assert_eq!(pile(&w), vec![b, a], "the newer object lies on top");
    let top = w.floor_object_glyphs()[&HERE].0;
    assert_eq!(top, w.arena.items[b].class.symbol());

    // a freed slot is used again: the newer object has the lower slot
    w.arena.destroy_item(a);
    let c = floor(&mut w, K::ARROW, 1, HERE);
    assert_eq!(slot(c), slot(a), "the slot of the dagger is used again");
    assert_eq!(pile(&w), vec![c, b]);
    // what the map shows is the top object: the arrow's class, not the food's
    let top = w.floor_object_glyphs()[&HERE].0;
    assert_eq!(top, w.arena.items[c].class.symbol());
    assert_ne!(top, w.arena.items[b].class.symbol());

    // an object that stays where it is keeps its number
    let link = w.arena.items[b].link;
    w.arena.items[b].quantity = 2;
    assert_eq!(w.arena.items[b].link, link);
    assert_eq!(pile(&w), vec![c, b]);

    // a drop goes on top, too
    let d = carry(&mut w, K::DAGGER, 1);
    act(&mut w, ActionAst::Drop(0));
    assert_eq!(pile(&w)[0], d);
}

#[test]
fn an_object_goes_under_the_boulders() {
    let mut w = fresh();
    let a = floor(&mut w, K::DAGGER, 1, HERE);
    let b1 = floor(&mut w, K::BOULDER, 1, HERE);
    let b2 = floor(&mut w, K::BOULDER, 1, HERE);
    assert_eq!(pile(&w), vec![b2, b1, a]);
    let c = floor(&mut w, K::ARROW, 1, HERE);
    assert_eq!(pile(&w), vec![b2, b1, c, a], "under the last boulder");
    let b3 = floor(&mut w, K::BOULDER, 1, HERE);
    assert_eq!(pile(&w), vec![b3, b2, b1, c, a], "a boulder goes on top");
    // a dropped object goes under the boulders as well
    let d = carry(&mut w, K::FOOD_RATION, 1);
    act(&mut w, ActionAst::Drop(0));
    assert_eq!(pile(&w), vec![b3, b2, b1, d, c, a]);
    // and the map shows the boulder
    let top = w.floor_object_glyphs()[&HERE].0;
    assert_eq!(top, w.arena.items[b3].class.symbol());
}

#[test]
fn a_container_lists_the_newest_first() {
    let mut w = fresh();
    let sack = carry(&mut w, K::SACK, 1);
    let spawn = |w: &mut SimulationWorld, kind| {
        let id = floor(w, kind, 1, HERE);
        w.arena.items[id].location = ItemLocation::Limbo;
        w.add_to_container(sack, id)
    };
    let a = spawn(&mut w, K::DAGGER);
    let b = spawn(&mut w, K::FOOD_RATION);
    assert_eq!(w.arena.items_in_container(sack), vec![b, a]);
    w.arena.destroy_item(a);
    let c = spawn(&mut w, K::ARROW);
    assert_eq!(slot(c), slot(a), "the slot is used again");
    assert_eq!(w.arena.items_in_container(sack), vec![c, b]);
    assert!(w.arena.items[c].link > w.arena.items[b].link);
}

#[test]
fn overflow_objects_are_newest_first() {
    let mut w = fresh();
    let first = carry(&mut w, K::DAGGER, 1);
    let mut overflow = Vec::new();
    for kind in [K::ARROW, K::FOOD_RATION, K::SACK] {
        let id = floor(&mut w, kind, 1, HERE);
        w.arena.items[id].obj.invlet = '#';
        w.arena
            .set_location(id, ItemLocation::CarriedBy(w.player_id));
        overflow.push(id);
    }
    overflow.reverse();
    // C's inv_rank puts `#` before the letters
    let mut expected = overflow;
    expected.push(first);
    assert_eq!(w.invent(), expected, "`#` newest first, then the letters");
}

#[test]
fn the_order_survives_a_save() {
    let mut w = fresh();
    let a = floor(&mut w, K::DAGGER, 1, HERE);
    let b = floor(&mut w, K::FOOD_RATION, 1, HERE);
    w.arena.destroy_item(a);
    let c = floor(&mut w, K::ARROW, 1, HERE);
    let json = serde_json::to_string(&w.arena).unwrap();
    let mut loaded: EntityArena = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.items_at_floor(HERE), vec![c, b]);
    assert!(
        loaded.next_link >= loaded.items[c].link,
        "never behind a link"
    );
    let item = floor_record(&w, K::BOULDER);
    let d = loaded.spawn_item(item);
    assert_eq!(loaded.items_at_floor(HERE)[0], d, "a new object is newest");

    // a save without chain numbers (all 0) keeps the later slot on top
    let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
    old.as_object_mut().unwrap().remove("next_link");
    for slot in old["items"]["slots"].as_array_mut().into_iter().flatten() {
        if let Some(value) = slot.get_mut("value").and_then(|v| v.as_object_mut()) {
            value.remove("link");
        }
    }
    let loaded: EntityArena = serde_json::from_value(old).unwrap();
    assert_eq!(
        loaded.items_at_floor(HERE),
        vec![b, c],
        "equal numbers: the later slot"
    );
    assert!(loaded.items[c].link == 0 && loaded.next_link == 0);
}

fn floor_record(w: &SimulationWorld, kind: K) -> nethacked_arena::ItemRecord {
    let at = ItemLocation::Floor(HERE);
    let buc = nethacked_types::Buc::Uncursed;
    w.ruleset.create_item_record_by_id(kind, at, buc).unwrap()
}

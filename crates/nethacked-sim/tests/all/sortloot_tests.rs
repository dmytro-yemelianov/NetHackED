//! The order of a menu of objects (C `invent.c sortloot`, `sortloot_cmp`,
//! `loot_xname`). The traces `object-menus` and `names-events` hold the order
//! of the classes and names (agent: `stack_commands.rs`); here is what
//! decides between objects of one name.

#[path = "support/pack.rs"]
mod support;

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_data::ItemKindId as K;
use nethacked_sim::{SimulationWorld, SortLoot};
use nethacked_types::Buc;
use support::{carry, hero};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// A carried object, changed by `with`.
fn made(w: &mut SimulationWorld, kind: K, with: impl Fn(&mut ItemRecord)) -> ItemId {
    let id = carry(w, kind, 1);
    with(&mut w.arena.items[id]);
    id
}

/// Whether the objects, put in backwards, come out in their order.
fn assert_order(w: &mut SimulationWorld, want: &[ItemId]) {
    let backwards: Vec<ItemId> = want.iter().rev().copied().collect();
    assert_eq!(w.sortloot(&backwards, SortLoot::Loot), want);
}

#[test]
fn the_better_of_a_name_comes_first() {
    let mut w = hero();
    let buc = |buc| move |i: &mut ItemRecord| (i.buc, i.obj.bknown) = (buc, true);
    let mut order = vec![
        made(&mut w, K::DAGGER, buc(Buc::Blessed)),
        made(&mut w, K::DAGGER, buc(Buc::Uncursed)),
        made(&mut w, K::DAGGER, buc(Buc::Cursed)),
    ];
    // all of unknown curse state from here on, whatever it is
    order.push(made(&mut w, K::DAGGER, |i| i.obj.greased = true));
    order.push(made(&mut w, K::DAGGER, |i| {
        (i.obj.rknown, i.proofed) = (true, true)
    }));
    order.push(made(&mut w, K::DAGGER, |i| {
        (i.obj.known, i.enchantment) = (true, 3)
    }));
    order.push(made(&mut w, K::DAGGER, |i| {
        (i.obj.known, i.enchantment) = (true, -2)
    }));
    // an enchantment she does not know counts as the worst
    order.push(made(&mut w, K::DAGGER, |i| {
        (i.obj.known, i.enchantment, i.buc) = (false, 7, Buc::Blessed)
    }));
    for id in &order[..5] {
        w.arena.items[*id].obj.known = false;
    }
    order.push(made(&mut w, K::DAGGER, |i| i.erosion = 1));
    order.push(made(&mut w, K::DAGGER, |i| i.obj.oeroded2 = 2));
    assert_order(&mut w, &order);
}

#[test]
fn equal_objects_keep_their_order() {
    let mut w = hero();
    let ids: Vec<ItemId> = (0..4).map(|_| carry(&mut w, K::DART, 1)).collect();
    assert_order(&mut w, &ids[..1]);
    assert_eq!(w.sortloot(&ids, SortLoot::Loot), ids);
    // the name the hero gave one does not count
    w.arena.items[ids[3]].obj.oname = Some("Aaa".into());
    assert_eq!(w.sortloot(&ids, SortLoot::Loot), ids);
}

// C: invent.c loot_xname
#[test]
fn towels_go_by_wetness_and_globs_by_size() {
    let mut w = hero();
    let towels = [5, 1, 0].map(|wet| made(&mut w, K::TOWEL, |i| i.enchantment = wet));
    assert_order(&mut w, &towels);
    let globs =
        [60, 200, 400, 900].map(|owt| made(&mut w, K::GLOB_OF_GRAY_OOZE, |i| i.weight = owt));
    assert_order(&mut w, &globs);
}

#[test]
fn by_letter_the_class_comes_first_and_the_subclass_does_not() {
    let mut w = hero();
    let letters = |w: &SimulationWorld, ids: &[ItemId]| -> String {
        ids.iter().map(|id| w.inv_letter(*id)).collect()
    };
    let kinds = [
        (K::HELMET, 'A'),
        (K::LONG_SWORD, 'z'),
        (K::ARROW, 'B'),
        (K::DAGGER, 'c'),
        (K::SMALL_SHIELD, 'b'),
    ];
    let ids = kinds.map(|(kind, letter)| made(&mut w, kind, |i| i.obj.invlet = letter));
    let sorted = w.sortloot(&ids, SortLoot::Invlet);
    assert_eq!(letters(&w, &sorted), "czBbA");
    // by loot, missiles come before blades, and helmets before shields
    let sorted = w.sortloot(&ids, SortLoot::Loot);
    assert_eq!(letters(&w, &sorted), "BczAb");
}

/// The sort looks at every object, except for a blind hero.
#[test]
fn sorting_observes_the_objects() {
    let mut w = hero();
    let ids = [K::RUBY, K::OPAL].map(|kind| made(&mut w, kind, |i| i.obj.dknown = false));
    let seen = |w: &SimulationWorld| ids.map(|id| w.arena.items[id].obj.dknown);
    w.hero.afflictions.transient.blinded = 9;
    w.sortloot(&ids, SortLoot::Loot);
    assert_eq!(seen(&w), [false, false]);
    w.hero.afflictions.transient.blinded = 0;
    w.sortloot(&ids[..1], SortLoot::Loot);
    assert_eq!(seen(&w), [false, false], "one object is not sorted");
    w.sortloot(&ids, SortLoot::Loot);
    assert_eq!(seen(&w), [true, true]);
}

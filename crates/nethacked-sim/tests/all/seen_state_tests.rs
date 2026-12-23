//! What the hero sees of an object's state: a shop's goods, and what a square out of sight
//! keeps of it.

use nethacked_arena::ItemLocation;
use nethacked_dungeon::{SeenShop, SeenState};

use crate::shk_keeper_tests::{world_where, POST};

/// The goods are for sale while she is in the shop and has seen them up close; one of hers
/// that she put down is not.
// C: objnam.c doname_with_price
#[test]
fn the_goods_of_a_shop_are_for_sale() {
    let mut w = world_where("shop-pay-leave", |w| w.hero_rooms.ushops[0] != 0);
    let goods: Vec<_> = {
        let on_floor = |l: &ItemLocation| matches!(l, ItemLocation::Floor(c) if *c != POST);
        let ids = w.arena.items.iter().filter(|(_, i)| on_floor(&i.location));
        ids.map(|(id, _)| id).collect()
    };
    let shop = |w: &nethacked_sim::SimulationWorld, id| w.seen_object(id, false).state.shop;
    let mut sold = None;
    for &id in &goods {
        w.arena.items[id].obj.dknown = false;
        assert_eq!(w.seen_object(id, false).state, SeenState::default());
        w.arena.items[id].obj.dknown = true;
        if shop(&w, id) == Some(SeenShop::ForSale) {
            sold = Some(id);
        }
    }
    let id = sold.expect("the shop sells something");
    w.arena.items[id].obj.no_charge = true;
    assert_eq!(shop(&w, id), Some(SeenShop::NoCharge));
    w.arena.items[id].obj.no_charge = false;
    w.arena.items[id].obj.unpaid = true;
    assert_eq!(shop(&w, id), Some(SeenShop::Unpaid));
}

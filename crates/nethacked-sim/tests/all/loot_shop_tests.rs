//! A shop's container: what the hero puts in is offered to the keeper first
//! (C pickup.c `in_container`, `use_container`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::{ActionAst, SimulationWorld};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack.rs"]
mod pack;

use crate::p1_pay_tests::store;
use pack::{carry, floor};

fn act(w: &mut SimulationWorld, action: ActionAst) {
    w.step_player_action(action);
}

/// A general store with a chest under the hero, who has a pick-axe the keeper
/// buys; the chest is hers with `hers`.
fn stocked(hers: bool) -> (SimulationWorld, [ItemId; 2]) {
    let (mut w, _) = store(0);
    let axe = carry(&mut w, K::PICK_AXE, 1);
    let here = w.hero_coord();
    let chest = floor(&mut w, K::CHEST, 1, here);
    let c = &mut w.arena.items[chest];
    c.location = ItemLocation::Floor(here);
    (c.locked, c.trapped, c.obj.no_charge) = (false, false, hers);
    (w, [axe, chest])
}

fn choose(w: &mut SimulationWorld, letter: char) {
    let rows = w.pending_question().expect("the menu").rows;
    let row = rows.iter().position(|r| r.letter == letter).unwrap();
    act(w, ActionAst::Answer(Reply::Picks(vec![(row, 0)])));
}

/// Puts the axe in, up to the offer if there is one.
fn put_in(w: &mut SimulationWorld, axe: ItemId) {
    act(w, ActionAst::Loot);
    choose(w, 'i');
    let rows = w.pending_question().unwrap().rows;
    let row = rows.iter().position(|r| r.item == axe).unwrap();
    act(w, ActionAst::Answer(Reply::Picks(vec![(row, 0)])));
}

// C: pickup.c in_container (sellobj), use_container (SELL_DELIBERATE)
#[test]
fn a_thing_put_into_the_shops_chest_is_offered_for_sale() {
    for (reply, sold) in [(Reply::Yes, true), (Reply::No, false)] {
        let (mut w, [axe, chest]) = stocked(false);
        let gold = w.player_gold;
        put_in(&mut w, axe);
        assert!(matches!(w.pending, Some(PendingQuestion::Sell(_))));
        act(&mut w, ActionAst::Answer(reply));
        assert!(w.pending.is_none());
        assert_eq!(w.arena.items_in_container(chest), [axe]);
        assert_eq!(w.player_gold > gold, sold);
        assert_eq!(w.arena.items[axe].obj.no_charge, !sold);
    }
}

// C: pickup.c out_container (addtobill)
#[test]
fn what_is_taken_out_of_the_shops_chest_is_on_the_bill() {
    let (mut w, [_, chest]) = stocked(false);
    let here = w.hero_coord();
    let ware = floor(&mut w, K::DAGGER, 1, here);
    w.arena.items[ware].location = ItemLocation::InContainer(chest);
    act(&mut w, ActionAst::Loot);
    choose(&mut w, 'o');
    act(&mut w, ActionAst::Answer(Reply::Picks(vec![(0, 0)])));
    assert!(w.invent().contains(&ware));
    assert!(w.is_unpaid(ware));
}

// C: pickup.c use_container: "don't sell when putting the item into your own container"
#[test]
fn her_own_chest_in_a_shop_takes_it_without_an_offer() {
    let (mut w, [axe, chest]) = stocked(true);
    let gold = w.player_gold;
    put_in(&mut w, axe);
    assert!(w.pending.is_none());
    assert_eq!(w.arena.items_in_container(chest), [axe]);
    assert_eq!(w.player_gold, gold);
}

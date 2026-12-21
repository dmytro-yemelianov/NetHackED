//! Card Y3: what the hero picks up in a shop, from C pickup.c `pick_obj` and
//! `out_container`: the bill first, the pack next, and the Kops only when she
//! robs the shop from outside it. The scene is the general store of the trace
//! shop-general, the hero on its gloves (24 zorkmids in the trace).

use nethacked_arena::{BillX, ItemId, ItemLocation};
use nethacked_data::{create_item_record, ItemKindId as K};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Buc, Coord};

use crate::shk_keeper_tests::{keeper, said, world_where, POST};

/// The hero on the store's gloves, which are what lies there.
fn on_the_gloves() -> (SimulationWorld, ItemId) {
    let w = world_where("shop-general", |w| {
        let gloves = w.arena.items_at_floor(w.hero_coord()).into_iter().next();
        gloves.is_some() && w.clone().costly_spot(w.hero_coord())
    });
    let gloves = w.arena.items_at_floor(w.hero_coord())[0];
    (w, gloves)
}

fn in_pack(w: &SimulationWorld, obj: ItemId) -> bool {
    w.arena.items[obj].location == ItemLocation::CarriedBy(w.player_id)
}

/// `n` of `otyp` on the floor at `at`, and nothing else.
fn alone(w: &mut SimulationWorld, otyp: K, n: u32, at: Coord) -> ItemId {
    for id in w.arena.items_at_floor(at) {
        w.arena.destroy_item(id);
    }
    let mut item = create_item_record(otyp, ItemLocation::Floor(at), Buc::Uncursed);
    item.quantity = n;
    item.obj.o_id = w.next_ident();
    w.arena.spawn_item(item)
}

fn bill(w: &SimulationWorld) -> Vec<BillX> {
    let eshk = w.arena.actors[keeper(w)].mon.eshk.clone();
    eshk.expect("a shopkeeper").bill.clone()
}

fn kops(w: &SimulationWorld) -> usize {
    let is_kop = |m: &&nethacked_arena::ActorId| w.arena.actors[**m].name.contains("Kop");
    w.fmon().iter().filter(is_kop).count()
}

// C: pickup.c pick_obj
#[test]
fn an_object_of_the_shop_goes_on_the_bill_once_and_no_one_calls_the_kops() {
    let (mut w, gloves) = on_the_gloves();
    let o_id = w.arena.items[gloves].obj.o_id;
    let lines = said(&w.step_player_action(ActionAst::PickUp));
    let bill = bill(&w);
    assert_eq!(bill.len(), 1, "{lines:?}");
    assert_eq!((bill[0].bo_id, bill[0].price, bill[0].bquan), (o_id, 24, 1));
    assert!(w.arena.items[gloves].obj.unpaid);
    let last = "a - a pair of leather gloves (unpaid, 24 zorkmids).".to_string();
    assert!(lines.contains(&last), "{lines:?}");
    assert_eq!(kops(&w), 0);
}

// C: pickup.c pickup_object (splitobj), pick_obj
#[test]
fn a_part_of_a_pile_is_billed_for_that_part() {
    let (mut w, _) = on_the_gloves();
    let here = w.hero_coord();
    let pile = alone(&mut w, K::DART, 5, here);
    w.step_player_action(ActionAst::PickUpSome {
        picks: vec![(0, 2)],
    });
    let bill = bill(&w);
    assert_eq!(bill.len(), 1);
    assert_eq!(bill[0].bquan, 2);
    assert_ne!(bill[0].bo_id, w.arena.items[pile].obj.o_id);
    let left = &w.arena.items[pile];
    assert_eq!((left.quantity, left.obj.unpaid), (3, false));
}

// C: shk.c addtobill, costly_gold
#[test]
fn gold_of_the_shop_is_a_debt_and_no_entry() {
    let (mut w, _) = on_the_gloves();
    let here = w.hero_coord();
    let purse = w.player_gold;
    alone(&mut w, K::GOLD_PIECE, 30, here);
    w.step_player_action(ActionAst::PickUp);
    assert_eq!(w.player_gold, purse + 30);
    assert!(bill(&w).is_empty());
    let eshk = w.arena.actors[keeper(&w)].mon.eshk.clone().unwrap();
    assert_eq!((eshk.debit, eshk.loan), (30, 30));
}

// C: shk.c costly_spot: not on the shopkeeper's own square
#[test]
fn the_free_spot_bills_nothing() {
    let (mut w, _) = on_the_gloves();
    let (shk, hero) = (keeper(&w), w.player_id);
    let here = w.hero_coord();
    w.arena.actors[shk].coord = here;
    w.arena.actors[hero].coord = POST;
    let dart = alone(&mut w, K::DART, 1, POST);
    w.step_player_action(ActionAst::PickUp);
    assert!(in_pack(&w, dart));
    assert!(bill(&w).is_empty() && !w.arena.items[dart].obj.unpaid);
}

// C: shk.c addtobill: "if (obj->no_charge && !container)"
#[test]
fn an_object_of_no_charge_is_hers() {
    let (mut w, gloves) = on_the_gloves();
    w.arena.items[gloves].obj.no_charge = true;
    w.step_player_action(ActionAst::PickUp);
    let obj = &w.arena.items[gloves].obj;
    assert_eq!((obj.unpaid, obj.no_charge), (false, false));
    assert!(bill(&w).is_empty() && in_pack(&w, gloves));
}

// C: pickup.c out_container
#[test]
fn an_object_out_of_the_shops_box_is_billed_and_out_of_her_own_is_not() {
    for hers in [false, true] {
        let (mut w, _) = on_the_gloves();
        let here = w.hero_coord();
        let sack = alone(&mut w, K::SACK, 1, here);
        if hers {
            w.arena.items[sack].location = ItemLocation::CarriedBy(w.player_id);
        }
        let place = ItemLocation::InContainer(sack);
        let mut dart = create_item_record(K::DART, place, Buc::Uncursed);
        dart.obj.o_id = w.next_ident();
        let dart = w.arena.spawn_item(dart);
        w.lift_out(dart, sack, &mut Vec::new());
        assert!(in_pack(&w, dart));
        assert_eq!(bill(&w).len(), usize::from(!hers));
        assert_eq!(w.arena.items[dart].obj.unpaid, !hers);
        assert_eq!(kops(&w), 0);
    }
}

// C: shk.c globby_bill_fixup, her glob into the shop's: credit, or her debt less
#[test]
fn a_glob_given_to_the_shops_is_credit_or_pays_the_debt() {
    let give = |debit: i64| {
        let (mut w, _) = on_the_gloves();
        let (here, shk) = (w.hero_coord(), keeper(&w));
        let theirs = alone(&mut w, K::GLOB_OF_GRAY_OOZE, 1, here);
        let place = ItemLocation::CarriedBy(w.player_id);
        let hers = create_item_record(K::GLOB_OF_GRAY_OOZE, place, Buc::Uncursed);
        let hers = w.arena.spawn_item(hers);
        w.arena.actors[shk].mon.eshk.as_mut().unwrap().debit = debit;
        let mut events = Vec::new();
        w.globby_bill_fixup(theirs, hers, &mut events);
        let eshk = w.arena.actors[shk].mon.eshk.clone().unwrap();
        (said(&events), eshk.credit, eshk.debit)
    };
    let (lines, credit, debit) = give(0);
    let zm = if credit == 1 { "zorkmid" } else { "zorkmids" };
    let line = format!("The glob of gray ooze established {credit} {zm} credit.");
    assert_eq!((lines, debit), (vec![line], 0));
    assert!(credit > 0);
    let (lines, none, left) = give(1000);
    let line = "The donated glob of gray ooze partially pays off your debt.";
    assert_eq!((lines, none), (vec![line.to_string()], 0));
    assert_eq!(left, 1000 - credit);
}

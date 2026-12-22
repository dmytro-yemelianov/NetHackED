//! Card P1: `#pay` (shk.c `dopay` and what it calls) beside the traces of `oracle_shops.rs`: the
//! scene is shop-general's, with the hero in Holmavik's store.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Coord, Direction};

#[allow(dead_code)]
#[path = "support/bill.rs"]
mod bill;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack.rs"]
mod pack;

use crate::shk_keeper_tests::{keeper, said, world_where};
use pack::carry;

const THANKS: &str = "\"Thank you for shopping in Holmavik's general store!\"";

/// The hero in the store with `gold`, and its keeper.
pub(crate) fn store(gold: u32) -> (SimulationWorld, ActorId) {
    let mut w = world_where("shop-general", |w| w.clone().costly_spot(w.hero_coord()));
    w.player_gold = gold;
    let shk = keeper(&w);
    (w, shk)
}

pub(crate) fn eshk(w: &mut SimulationWorld, shk: ActorId) -> &mut nethacked_arena::Eshk {
    w.arena.actors[shk].mon.eshk.as_deref_mut().unwrap()
}

/// `quan` of `kind` in her pack, on the bill at `price` each.
fn owed(w: &mut SimulationWorld, shk: ActorId, kind: K, quan: u32, price: i64) -> ItemId {
    let obj = carry(w, kind, quan);
    bill::on_bill(w, shk, obj, price);
    obj
}

/// The game's turn and the energy she has left in it.
fn time(w: &SimulationWorld) -> (u64, u32) {
    (w.scheduler.turn, w.scheduler.hero_energy)
}

fn pay(w: &mut SimulationWorld) -> Vec<String> {
    said(&w.step_player_action(ActionAst::Pay))
}

fn pick(w: &mut SimulationWorld, rows: &[usize]) -> Vec<String> {
    let picks = Reply::Picks(rows.iter().map(|&r| (r, 0)).collect());
    said(&w.step_player_action(ActionAst::Answer(picks)))
}

fn menu(w: &SimulationWorld) -> Vec<String> {
    let q = w.pending_question().expect("the menu");
    assert_eq!(q.text, "Pay for which items?");
    let mut lines: Vec<String> = q.rows.iter().map(|r| r.text.clone()).collect();
    for (at, head) in q.heads.iter().rev() {
        lines.insert(*at, head.clone());
    }
    lines
}

// C: shk.c make_itemized_bill, sortbill_cmp, menu_pick_pay_items, reject_purchase, update_bill
#[test]
fn the_used_up_part_of_a_stack_is_paid_for_before_the_rest() {
    let (mut w, shk) = store(1000);
    let daggers = owed(&mut w, shk, K::DAGGER, 5, 4);
    owed(&mut w, shk, K::PICK_AXE, 1, 100);
    w.arena.items[daggers].quantity = 2;
    assert!(pay(&mut w).is_empty());
    let rows = [
        "Used up item:",
        " 12 Zm, 3 daggers",
        "Unpaid items:",
        "100 Zm, a pick-axe",
        "  8 Zm, 2 daggers",
    ];
    assert_eq!(menu(&w), rows);
    // the intact ones alone
    let turn = w.clone().step_player_action(ActionAst::Wait);
    assert_eq!(
        said(&turn),
        ["Pay for which items?"],
        "nothing else is read"
    );
    let no = "\"Please pay for the other daggers before buying these.\"";
    assert_eq!(pick(&mut w, &[2]), [no]);
    assert_eq!((w.player_gold, bill::bill(&w, shk).len()), (1000, 2));
    // both parts: the entry leaves the bill with the second
    pay(&mut w);
    let bought = [
        "You paid for 3 daggers at a cost of 12 gold pieces.",
        "You bought 2 daggers for 8 gold pieces.",
        THANKS,
    ];
    assert_eq!(pick(&mut w, &[0, 2]), bought);
    assert_eq!((w.player_gold, w.arena.items[daggers].quantity), (980, 2));
    assert!(!w.arena.items[daggers].obj.unpaid);
    assert_eq!(bill::bill(&w, shk).len(), 1);
}

// C: shk.c dopay (Escape)
#[test]
fn escape_and_an_empty_choice_buy_nothing_and_take_no_time() {
    let (mut w, shk) = store(1000);
    owed(&mut w, shk, K::DAGGER, 1, 4);
    for reply in [Reply::Quit, Reply::Picks(Vec::new())] {
        let moves = time(&w);
        pay(&mut w);
        assert!(w.step_player_action(ActionAst::Answer(reply)).is_empty());
        assert!(w.pending_question().is_none());
        assert_eq!((time(&w), w.player_gold), (moves, 1000));
    }
}

// C: shk.c buy_container; objnam.c paydoname
#[test]
fn a_container_is_bought_with_what_it_holds() {
    for (unpaid, row, said) in [
        (
            true,
            "25 Zm, an unpaid sack and its contents",
            "You bought a sack and its contents for 25 gold pieces.",
        ),
        (
            false,
            "5 Zm, the contents of your sack",
            "You bought the contents of your sack for 5 gold pieces.",
        ),
    ] {
        let (mut w, shk) = store(1000);
        w.makeknown(K::SACK);
        let sack = carry(&mut w, K::SACK, 1);
        w.observe_object(sack);
        if unpaid {
            bill::on_bill(&mut w, shk, sack, 20);
        }
        let dagger = owed(&mut w, shk, K::DAGGER, 1, 10);
        w.arena
            .set_location(dagger, ItemLocation::InContainer(sack));
        pay(&mut w);
        assert_eq!(menu(&w), [row]);
        assert_eq!(pick(&mut w, &[0]), [said, THANKS]);
        assert!(bill::bill(&w, shk).is_empty());
        for obj in [sack, dagger] {
            let o = &w.arena.items[obj].obj;
            assert!(!o.unpaid && !o.no_charge);
        }
    }
}

// C: shk.c buy_container, pay_billed_items, insufficient_funds
#[test]
fn a_hero_too_poor_is_told_so() {
    let (mut w, shk) = store(9);
    owed(&mut w, shk, K::DAGGER, 1, 10);
    let one = "You don't have enough gold to buy the item on your bill.";
    assert_eq!(pay(&mut w), [one]);
    owed(&mut w, shk, K::PICK_AXE, 1, 50);
    let any = "You don't have enough gold to buy any of the items you've picked.";
    assert_eq!(pay(&mut w), [any]);
    w.player_gold = 10;
    pay(&mut w);
    let short = "You don't have gold enough to pay for a pick-axe.";
    assert_eq!(pick(&mut w, &[0]), [short]);
    w.player_gold = 0;
    assert_eq!(pay(&mut w), ["You have no gold or credit."]);
    // her credit pays, then her gold
    (eshk(&mut w, shk).credit, w.player_gold) = (45, 6);
    pay(&mut w);
    let bought = [
        "The price is partially covered by your credit.",
        "You bought a pick-axe for 50 gold pieces.",
        THANKS,
    ];
    assert_eq!(pick(&mut w, &[0]), bought);
    assert_eq!((eshk(&mut w, shk).credit, w.player_gold), (0, 1));
}

// C: shk.c dopay
#[test]
fn a_debt_is_paid_from_the_credit_then_the_purse() {
    let owe = "You owe Holmavik 20 zorkmids for the use of merchandise.";
    let pick_up = "You owe Holmavik 20 zorkmids you picked up in the store.";
    let both = "You owe Holmavik 20 zorkmids for gold picked up and the use of merchandise.";
    let offset = "That debt is partially offset by your credit.";
    type Purse = (i64, i64, u32);
    #[rustfmt::skip]
    let cases: [(Purse, &[&str], Purse); 5] = [
        ((0, 0, 100), &[owe, "You pay that debt.", THANKS], (0, 0, 80)),
        ((20, 30, 5), &[pick_up, "Your debt is covered by your credit.", THANKS], (10, 0, 5)),
        ((5, 8, 100), &[both, offset, "You pay the remainder.", THANKS], (0, 0, 88)),
        ((0, 8, 11), &[owe, "But you don't have enough gold or credit."], (8, 20, 11)),
        ((0, 0, 11), &[owe, "But you don't have enough gold."], (0, 20, 11)),
    ];
    for ((loan, credit, gold), lines, after) in cases {
        let (mut w, shk) = store(gold);
        let e = eshk(&mut w, shk);
        (e.debit, e.loan, e.credit) = (20, loan, credit);
        assert_eq!(pay(&mut w), lines);
        let e = eshk(&mut w, shk);
        assert_eq!((e.credit, e.debit, w.player_gold), after);
    }
}

// C: shk.c dopay
#[test]
fn a_shopkeeper_who_is_owed_nothing_robbed_or_angry() {
    let (mut w, shk) = store(0);
    let owes = "You do not owe Holmavik anything.";
    assert_eq!(pay(&mut w), [owes, "Moreover, you have no gold."]);
    // robbed, and she has too little
    (eshk(&mut w, shk).robbed, w.player_gold) = (300, 100);
    let blood = "Holmavik is after blood, not gold!";
    let few = "Besides, you don't have enough to interest her.";
    assert_eq!(pay(&mut w), [blood, few]);
    // half of it is enough
    w.player_gold = 200;
    let lines = pay(&mut w);
    let part = "you partially compensate Holmavik for her losses.";
    let since = "But since her shop has been robbed recently,";
    assert_eq!(lines, [blood, since, part]);
    assert_eq!((eshk(&mut w, shk).robbed, w.player_gold), (0, 0));
    // angry: a thousand, and he is not her customer
    w.arena.actors[shk].is_peaceful = false;
    eshk(&mut w, shk).surcharge = true;
    eshk(&mut w, shk).customer = "another".into();
    let hide = "Holmavik is after your hide, not your gold!";
    assert_eq!(pay(&mut w)[..2], [hide, "Moreover, you have no gold."]);
    let (mut w, shk) = store(1200);
    w.arena.actors[shk].is_peaceful = false;
    eshk(&mut w, shk).surcharge = true;
    eshk(&mut w, shk).customer = "another".into();
    let lines = pay(&mut w);
    let give = "You try to appease the angry Holmavik by giving her 1000 gold pieces.";
    assert_eq!(lines[1], give);
    assert_eq!(w.player_gold, 200);
    assert!(w.arena.actors[shk].is_peaceful, "{lines:?}");
}

// C: uhitm.c do_attack, shk.c dopay
#[test]
fn running_into_the_shopkeeper_pays_and_takes_the_move_alone() {
    let (mut w, shk) = store(1000);
    let hero = w.player_id;
    let at = w.arena.actors[shk].coord;
    // beside his post, inside the store
    w.arena.actors[hero].coord = Coord::new_unchecked(at.x + 1, at.y);
    w.move_update(false);
    owed(&mut w, shk, K::DAGGER, 1, 4);
    let before = time(&w);
    w.step_player_action(ActionAst::Move(Direction::West));
    assert!(w.pending_question().is_some());
    assert_eq!(time(&w), before, "C is in the menu");
    let mut waited = w.clone();
    pick(&mut w, &[0]);
    // as much time as the same move with nothing bought
    waited.step_player_action(ActionAst::Answer(Reply::Quit));
    assert_eq!(time(&w), time(&waited));
    assert_ne!(time(&w), before);
}

// C: shk.c dopay ("Pay whom?")
#[test]
fn the_square_picked_for_pay_whom_must_hold_a_shopkeeper_near_enough() {
    let (mut w, shk) = store(100);
    let (hero, at) = (w.hero_coord(), w.arena.actors[shk].coord);
    let say = |w: &mut SimulationWorld, at| {
        let mut events = Vec::new();
        let who = w.pay_whom(at, &mut events);
        (who, said(&events))
    };
    let line = |s: &str| (None, vec![s.to_string()]);
    assert_eq!(say(&mut w, None), line("Try again..."));
    assert_eq!(
        say(&mut w, Some(hero)),
        line("You are generous to yourself.")
    );
    let floor = Coord::new_unchecked(hero.x + 1, hero.y);
    let none = "There is no one there to receive your payment.";
    assert_eq!(say(&mut w, Some(floor)), line(none));
    let far = Coord::new_unchecked(2, 2);
    assert_eq!(say(&mut w, Some(far)), line("You can't see anyone there."));
    assert_eq!(say(&mut w, Some(at)), (Some(shk), Vec::new()));
}

// C: shk.c shopper_financial_report, credit_report
#[test]
fn the_reports_of_credit_and_debt() {
    let (mut w, shk) = store(100);
    let report = |w: &mut SimulationWorld| {
        let mut events = Vec::new();
        w.shopper_financial_report(&mut events);
        said(&events)
    };
    assert_eq!(report(&mut w), ["You have no credit or debt in here."]);
    owed(&mut w, shk, K::DAGGER, 2, 4);
    eshk(&mut w, shk).debit = 1;
    let debt = "You owe Holmavik 9 zorkmids.";
    assert_eq!(report(&mut w), ["You have no credit in here.", debt]);
    eshk(&mut w, shk).credit = 7;
    let credit = "You have 7 zorkmids credit at Holmavik's general store.";
    assert_eq!(report(&mut w), [credit, debt]);

    let mut events = Vec::new();
    w.credit_report(shk, false, true, &mut events);
    eshk(&mut w, shk).credit = 5;
    w.credit_report(shk, true, false, &mut events);
    w.credit_report(shk, false, true, &mut events);
    w.credit_report(shk, true, false, &mut events); // nothing changed
    eshk(&mut w, shk).debit = 4;
    w.credit_report(shk, true, false, &mut events);
    let want = [
        "Your credit has been reduced by 2 zorkmids.",
        "Your debt has increased by 3 zorkmids.",
    ];
    assert_eq!(said(&events), want);
}

// C: shk.c money2u
#[test]
fn gold_falls_to_the_floor_where_the_pack_has_no_room() {
    let (mut w, shk) = store(0);
    let of_shk = |w: &SimulationWorld| -> u32 {
        let coins = w.minvent(shk).into_iter().map(|o| &w.arena.items[o]);
        coins
            .filter(|i| i.name == "gold piece")
            .map(|i| i.quantity)
            .sum()
    };
    let had = of_shk(&w);
    assert!(had > 12, "{had}");
    w.money2u(shk, 5, &mut Vec::new());
    assert_eq!((w.player_gold, of_shk(&w)), (5, had - 5));
    w.player_gold = 0;
    while w.invent().len() < 52 {
        carry(&mut w, K::DAGGER, 1);
    }
    let mut events = Vec::new();
    w.money2u(shk, 7, &mut events);
    assert_eq!(said(&events)[0], "You have no room for the gold!");
    assert_eq!((w.player_gold, of_shk(&w)), (0, had - 12));
    let here = w.arena.items_at_floor(w.hero_coord()).into_iter();
    let coins = here
        .map(|o| &w.arena.items[o])
        .filter(|i| i.name == "gold piece");
    assert_eq!(coins.map(|i| i.quantity).sum::<u32>(), 7);
}

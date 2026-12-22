//! Card P2: selling, and the hero's death in a shop (shk.c `sellobj`, `paybill` and what they
//! call) beside the traces shop-sell and shop-credit: the scene is `p1_pay_tests::store`,
//! Holmavik's general store.

use nethacked_arena::{ActorId, ItemId, ItemLocation, BILLSZ};
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::Coord;

#[allow(dead_code)]
#[path = "support/bill.rs"]
mod bill;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack.rs"]
mod pack;

use crate::p1_pay_tests::{eshk, store};
use crate::shk_keeper_tests::{said, DOOR, POST};
use pack::{carry, floor};

fn drop_it(w: &mut SimulationWorld, obj: ItemId) -> Vec<String> {
    let idx = w.invent().iter().position(|&i| i == obj).unwrap();
    said(&w.step_player_action(ActionAst::Drop(idx)))
}

fn answer(w: &mut SimulationWorld, reply: Reply) -> Vec<String> {
    said(&w.step_player_action(ActionAst::Answer(reply)))
}

fn asked(w: &SimulationWorld) -> String {
    w.pending_question().expect("an offer").text
}

/// The gold of the keeper becomes `quan`; none for 0.
fn shk_gold(w: &mut SimulationWorld, shk: ActorId, quan: u32) {
    for o in w.minvent(shk) {
        if w.arena.items[o].name == "gold piece" {
            match quan {
                0 => w.arena.set_location(o, ItemLocation::Limbo),
                _ => w.arena.items[o].quantity = quan,
            }
        }
    }
}

fn put_in(w: &mut SimulationWorld, bag: ItemId, kind: K, quan: u32) -> ItemId {
    let obj = floor(w, kind, quan, w.hero_coord());
    w.observe_object(obj);
    w.arena.set_location(obj, ItemLocation::InContainer(bag));
    obj
}

// C: shk.c donate_gold
#[test]
fn gold_given_pays_the_debt_and_the_rest_is_credit() {
    let part = "Your debt is partially paid off.";
    let paid = "Your debt is paid off.";
    type Account = (i64, i64, i64); // credit, debit, loan
    #[rustfmt::skip]
    let cases: [(Account, bool, &[&str], Account); 7] = [
        ((0, 25, 15), true, &[part], (0, 15, 5)),
        ((0, 25, 5), true, &[part], (0, 15, 0)),
        ((3, 10, 10), true, &[paid], (3, 0, 0)),
        ((0, 4, 4), true, &[paid, "You have established 6 zorkmids credit."], (6, 0, 0)),
        ((0, 9, 0), false, &[paid, "You have re-established 1 zorkmid credit."], (1, 0, 0)),
        ((2, 0, 0), true, &["10 zorkmids added to your credit; total is now 12 zorkmids."], (12, 0, 0)),
        ((2, 0, 0), false, &["10 zorkmids added back to your credit; total is now 12 zorkmids."], (12, 0, 0)),
    ];
    for (before, selling, lines, after) in cases {
        let (mut w, shk) = store(0);
        let e = eshk(&mut w, shk);
        (e.credit, e.debit, e.loan) = before;
        let mut events = Vec::new();
        w.donate_gold(10, shk, selling, &mut events);
        assert_eq!(said(&events), lines);
        let e = eshk(&mut w, shk);
        assert_eq!((e.credit, e.debit, e.loan), after);
    }
}

/// The draws of a call in C's order: function, argument, result.
fn tape(w: &mut SimulationWorld, draws: &[(&str, i64, i64)]) {
    let draw = |(func, arg, result): &(&str, i64, i64)| nethacked_sim::oracle::Draw {
        func: (*func).into(),
        args: vec![*arg],
        result: *result,
        site: String::new(),
    };
    w.attach_tape(draws.iter().map(draw).collect());
}

/// `store` with a hero who hallucinates.
fn hallucinating(gold: u32) -> (SimulationWorld, ActorId) {
    let (mut w, shk) = store(gold);
    w.hero.afflictions.transient.hallucinating = 50;
    (w, shk)
}

/// `ROLL_FROM(currencies)`: 5 is "credit chit", 13 "quatloo" (invent.c:1521).
const CHIT: (&str, i64, i64) = ("rn2", 21, 5);
const QUATLOO: (&str, i64, i64) = ("rn2", 21, 13);

// C: invent.c currency; shk.c donate_gold
#[test]
fn a_hallucinating_hero_is_credited_in_a_currency_of_each_draw() {
    type Draws<'a> = &'a [(&'a str, i64, i64)];
    #[rustfmt::skip]
    let cases: [(i64, i64, Draws, &str); 3] = [
        (0, 0, &[CHIT], "You have established 10 credit chits credit."),
        // the amount that is added, then the total
        (2, 0, &[CHIT, QUATLOO], "10 credit chits added to your credit; total is now 12 quatloos."),
        (0, 25, &[], "Your debt is partially paid off."),
    ];
    for (credit, debit, draws, line) in cases {
        let (mut w, shk) = hallucinating(0);
        (eshk(&mut w, shk).credit, eshk(&mut w, shk).debit) = (credit, debit);
        tape(&mut w, draws);
        let mut events = Vec::new();
        w.donate_gold(10, shk, true, &mut events);
        assert_eq!(said(&events), [line]);
        assert_eq!(w.tape_left(), 0);
    }
}

// C: invent.c currency; shk.c sellobj
#[test]
fn a_hallucinating_hero_is_offered_credit_in_a_currency_of_one_draw() {
    // SELL_DELIBERATE is asked about; SELL_NORMAL is not, and has no draw
    for (how, draws) in [(1, &[QUATLOO][..]), (0, &[])] {
        let (mut w, shk) = hallucinating(0);
        shk_gold(&mut w, shk, 0);
        let here = w.hero_coord();
        let axe = floor(&mut w, K::PICK_AXE, 1, here);
        w.observe_object(axe);
        w.sellobj_state(how);
        tape(&mut w, draws);
        let mut events = Vec::new();
        w.sellobj(axe, here, &mut events);
        assert_eq!(w.tape_left(), 0);
        let ask = w.pending_question().map(|q| q.text);
        assert_eq!(ask.is_some(), how == 1);
        let ask = ask.unwrap_or("Will you accept 22 quatloos in credit for ".into());
        assert!(
            ask.starts_with("Will you accept 22 quatloos in credit for "),
            "{ask}"
        );
    }
}

// C: shk.c sellobj; do.c dropz
#[test]
fn the_answer_to_an_offer_ends_the_drop() {
    for (reply, sold) in [(Reply::Yes, true), (Reply::No, false), (Reply::Quit, false)] {
        let (mut w, _) = store(0);
        let axe = carry(&mut w, K::PICK_AXE, 1);
        let turn = w.scheduler.turn;
        assert_eq!(drop_it(&mut w, axe), ["You drop a pick-axe."]);
        assert_eq!(w.scheduler.turn, turn, "C is in the question");
        let ask = "Holmavik offers 25 gold pieces for your pick-axe.  Sell it?";
        assert_eq!(asked(&w), ask);
        // nothing else is read
        assert_eq!(said(&w.step_player_action(ActionAst::Wait)), [ask]);
        assert_eq!(answer(&mut w, Reply::Text("x".into())), [ask]);
        let lines = answer(&mut w, reply);
        let line = "You sold a pick-axe for 25 gold pieces.";
        assert_eq!(lines.contains(&line.to_string()), sold, "{lines:?}");
        assert_eq!(w.player_gold, if sold { 25 } else { 0 });
        assert_eq!(w.arena.items[axe].obj.no_charge, !sold);
        assert_eq!(w.scheduler.turn, turn + 1);
    }
}

// C: shk.c sellobj
#[test]
fn a_shopkeeper_short_of_gold_offers_what_he_has_then_credit() {
    let (mut w, shk) = store(0);
    shk_gold(&mut w, shk, 7);
    let axe = carry(&mut w, K::PICK_AXE, 1);
    drop_it(&mut w, axe);
    let ask = "Holmavik offers only 7 gold pieces for your pick-axe.  Sell it?";
    assert_eq!(asked(&w), ask);

    let present = "Holmavik cannot pay you at present.";
    for (credit, more) in [(0, ""), (5, "additional ")] {
        for sold in [true, false] {
            let (mut w, shk) = store(0);
            shk_gold(&mut w, shk, 0);
            eshk(&mut w, shk).credit = credit;
            let axe = carry(&mut w, K::PICK_AXE, 1);
            assert_eq!(drop_it(&mut w, axe), ["You drop a pick-axe.", present]);
            let ask = "Will you accept 22 zorkmids in credit for a pick-axe?";
            assert_eq!(asked(&w), ask);
            let lines = answer(&mut w, if sold { Reply::Yes } else { Reply::No });
            let line = format!("You traded a pick-axe for 22 zorkmids in {more}credit.");
            assert_eq!(lines.contains(&line), sold, "{lines:?}");
            let now = credit + if sold { 22 } else { 0 };
            assert_eq!(eshk(&mut w, shk).credit, now);
            assert_eq!(w.arena.items[axe].obj.no_charge, !sold);
        }
    }
}

// C: shk.c sellobj, sellobj_state
#[test]
fn what_slips_from_her_fingers_is_sold_without_asking() {
    for (gold, line) in [
        (
            500,
            "You relinquish a pick-axe and receive 25 gold pieces in compensation.",
        ),
        (
            0,
            "You relinquish a pick-axe and acquire 22 zorkmids in credit.",
        ),
    ] {
        let (mut w, shk) = store(0);
        shk_gold(&mut w, shk, gold);
        let here = w.hero_coord();
        let axe = floor(&mut w, K::PICK_AXE, 1, here);
        w.observe_object(axe);
        let mut events = Vec::new();
        w.sellobj(axe, here, &mut events);
        assert_eq!(said(&events), [line]);
        assert!(w.pending_question().is_none());
        // SELL_DONTSELL: hers, and nothing is said
        let other = floor(&mut w, K::PICK_AXE, 1, here);
        let mut events = Vec::new();
        w.sellobj_state(2);
        w.sellobj(other, here, &mut events);
        assert!(events.is_empty() && w.arena.items[other].obj.no_charge);
    }
}

// C: shk.c sellobj
#[test]
fn an_angry_or_robbed_shopkeeper_pays_nothing() {
    let restock = "\"Thank you for your contribution to restock this recently plundered shop.\"";
    for angry in [true, false] {
        let (mut w, shk) = store(0);
        if angry {
            w.arena.actors[shk].is_peaceful = false;
            eshk(&mut w, shk).surcharge = true;
        } else {
            eshk(&mut w, shk).robbed = 500;
        }
        let axe = carry(&mut w, K::PICK_AXE, 1);
        let lines = drop_it(&mut w, axe);
        let line = if angry {
            "\"Thank you, scum!\""
        } else {
            restock
        };
        assert_eq!(lines[..2], ["You drop a pick-axe.", line]);
        assert!(w.pending_question().is_none() && w.player_gold == 0);
        assert!(!w.arena.items[axe].obj.no_charge, "it is the shop's");
        assert_eq!(eshk(&mut w, shk).robbed, 0);
    }
}

// C: shk.c sellobj
#[test]
fn what_no_shopkeeper_buys_stays_hers() {
    let no = "Holmavik seems uninterested.";
    // a full bill; a candle that burned; a half-eaten meal; a wand that is spent
    for case in 0..4 {
        let (mut w, shk) = store(0);
        let kind = [K::PICK_AXE, K::WAX_CANDLE, K::FOOD_RATION, K::PICK_AXE][case];
        let obj = carry(&mut w, kind, 1);
        match case {
            0 => {
                let here = w.hero_coord();
                let used = floor(&mut w, K::DAGGER, 1, here);
                bill::on_bill(&mut w, shk, used, 1);
                let entry = eshk(&mut w, shk).bill[0];
                eshk(&mut w, shk).bill = vec![entry; BILLSZ];
            }
            1 => w.arena.items[obj].obj.age = 1,
            2 => w.arena.items[obj].obj.oeaten = 100,
            _ => {
                w.sellobj_state(1);
                let at = w.hero_coord();
                w.arena.set_location(obj, ItemLocation::Floor(at));
                w.arena.items[obj].class = nethacked_types::ItemClass::Ball;
                w.sellobj(obj, at, &mut Vec::new());
                assert!(w.arena.items[obj].obj.no_charge);
                continue;
            }
        }
        let lines = drop_it(&mut w, obj);
        assert_eq!(lines[1], no, "{case}");
        assert!(w.arena.items[obj].obj.no_charge, "{case}");
    }
}

// C: shk.c sellobj (the query of a container)
#[test]
fn the_offer_for_a_container_says_whose_things_it_holds() {
    // whether the bag is the shop's; her things in it, and the shop's; the question; what
    // stands before `paydoname` in the sale; half of 2 for the bag, 50 for the pick-axe, 4 for
    // the dagger
    #[rustfmt::skip]
    let cases = [
        (false, 1, 0, "your bag and its contents.  Sell them?", "", 26),
        (false, 1, 1, "your bag and item inside.  Sell them?", "", 26),
        (false, 2, 1, "your bag and items inside.  Sell them?", "", 28),
        (true, 1, 0, "your item in the bag.  Sell it?", "", 25),
        (true, 2, 0, "your items in the bag.  Sell them?", "", 27),
        (true, 1, 1, "your item in the bag.  Sell it?", "some items inside ", 25),
    ];
    for (shops, hers, his, ask, some, offer) in cases {
        let (mut w, shk) = store(0);
        let bag = carry(&mut w, K::SACK, 1);
        if shops {
            bill::on_bill(&mut w, shk, bag, 2);
        }
        for kind in [K::PICK_AXE, K::DAGGER].iter().take(hers) {
            put_in(&mut w, bag, *kind, 1);
        }
        if his > 0 {
            let obj = put_in(&mut w, bag, K::FOOD_RATION, 1);
            bill::on_bill(&mut w, shk, obj, 45);
        }
        drop_it(&mut w, bag);
        assert!(asked(&w).ends_with(&format!("for {ask}")), "{}", asked(&w));
        let lines = answer(&mut w, Reply::Yes);
        let sale = format!("You sold {some}the contents of your bag for {offer} gold pieces.");
        assert!(lines.contains(&sale), "{lines:?}");
        assert_eq!(w.player_gold, offer, "{ask}");
        assert!(bill::bill(&w, shk).is_empty(), "{ask}");
    }
}

// C: shk.c sellobj (gold in a container)
#[test]
fn the_gold_in_a_container_is_credit_and_the_rest_may_not_sell() {
    let (mut w, shk) = store(0);
    let bag = carry(&mut w, K::SACK, 1);
    put_in(&mut w, bag, K::GOLD_PIECE, 40);
    let billed = put_in(&mut w, bag, K::DAGGER, 1);
    bill::on_bill(&mut w, shk, billed, 4);
    bill::on_bill(&mut w, shk, bag, 2);
    // the bag and the dagger are the shop's: only the gold is hers
    let lines = drop_it(&mut w, bag);
    assert_eq!(lines[1], "You have established 40 zorkmids credit.");
    assert!(w.pending_question().is_none());
    assert_eq!(eshk(&mut w, shk).credit, 40);
    assert!(bill::bill(&w, shk).is_empty());
}

/// The hero of `store` at `at`, dead or quitting, before her things go.
fn paybill(w: &mut SimulationWorld, at: Coord, croaked: i32) -> (bool, Vec<String>) {
    let hero = w.player_id;
    w.arena.actors[hero].coord = at;
    w.move_update(false);
    let mut events = Vec::new();
    let taken = w.paybill(croaked, false, &mut events);
    (taken, said(&events))
}

// C: shk.c paybill, inherits, set_repo_loc
#[test]
fn a_dead_hero_leaves_her_things_to_the_shopkeeper() {
    let inside = Coord::new_unchecked(22, 4);
    let outside = Coord::new_unchecked(21, 8);
    let behind_post = Coord::new_unchecked(POST.x, POST.y - 1);
    let gives = "Holmavik gratefully inherits all your possessions.";
    let all = "takes all your possessions.";
    let owed = "takes the 20 zorkmids you owed her.";
    // where; her debit; what was robbed; her gold; taken, the line's end, her gold after, repo
    #[rustfmt::skip]
    let cases = [
        (inside, 0, 0, 30, true, gives, 30, Some(inside)),
        (inside, 5, 0, 30, true, all, 0, Some(inside)),
        (DOOR, 5, 0, 30, true, all, 0, Some(behind_post)),
        (outside, 0, 0, 30, false, "", 30, None),
        (outside, 0, 20, 30, false, owed, 10, None),
        (outside, 0, 20, 12, true, all, 0, Some(behind_post)),
        (outside, 0, 20, 0, false, "", 0, None),
    ];
    for (at, debit, robbed, gold, takes, line, left, repo) in cases {
        let (mut w, shk) = store(gold);
        w.arena
            .items
            .retain(|_, i| i.location != ItemLocation::CarriedBy(w.player_id));
        (eshk(&mut w, shk).debit, eshk(&mut w, shk).robbed) = (debit, robbed);
        let (taken, lines) = paybill(&mut w, at, 1);
        let case = format!("{at:?} {debit} {robbed} {gold}: {lines:?}");
        assert_eq!((taken, w.player_gold), (takes, left), "{case}");
        assert!(lines.iter().all(|l| l.ends_with(line)), "{case}");
        assert_eq!(lines.is_empty(), line.is_empty(), "{case}");
        assert_eq!(w.hero_rooms.repo, repo.map(|c| (shk, c)), "{case}");
        assert!(eshk(&mut w, shk).debit == 0, "{case}");
        // finish_paybill: the gold she has left is his
        w.finish_paybill(&mut Vec::new());
        assert_eq!(w.player_gold, if taken { 0 } else { left }, "{case}");
    }
    // she escaped the dungeon: no one can reach her
    let (mut w, shk) = store(30);
    eshk(&mut w, shk).debit = 5;
    assert_eq!(paybill(&mut w, inside, -1), (false, Vec::new()));
    assert_eq!(eshk(&mut w, shk).debit, 5);
}

// C: invent.c currency; shk.c inherits
#[test]
fn a_hallucinating_hero_owed_in_a_currency_of_one_draw() {
    let (mut w, shk) = hallucinating(30);
    w.arena
        .items
        .retain(|_, i| i.location != ItemLocation::CarriedBy(w.player_id));
    eshk(&mut w, shk).robbed = 20;
    // the id of the gold he takes; the draw of noit_mhim after the currency's, rn2(4), is not
    // modelled (M8)
    tape(&mut w, &[("rnd", 2, 1), CHIT]);
    let (taken, lines) = paybill(&mut w, Coord::new_unchecked(21, 8), 1);
    assert_eq!((taken, w.player_gold, w.tape_left()), (false, 10, 0));
    assert!(
        lines[0].contains("takes the 20 credit chits you owed "),
        "{lines:?}"
    );
}

// C: shk.c paybill, inherits
#[test]
fn the_shopkeeper_who_comes_second_finds_nothing() {
    let (mut w, shk) = store(30);
    // a creditor from another level beside her
    let hero = w.hero_coord();
    let mut other = w.arena.actors[shk].clone();
    other.coord = Coord::new_unchecked(hero.x - 1, hero.y);
    let e = other.mon.eshk.as_deref_mut().unwrap();
    (e.shknam, e.shoplevel.dlevel, e.shoproom) = ("Asidonhopo".into(), 9, 9);
    e.debit = 50;
    let other = w.arena.spawn_actor(other);
    let (taken, lines) = paybill(&mut w, hero, 1);
    assert!(taken);
    assert_eq!(
        lines[0],
        "Holmavik gratefully inherits all your possessions."
    );
    assert!(lines[1].starts_with("Asidonhopo"), "{lines:?}");
    assert!(lines[1].ends_with("and disappears."), "{lines:?}");
    // a shopless shopkeeper does not stay
    assert_eq!(w.arena.actors[other].hp, 0);
}

// C: shk.c shkcatch
#[test]
fn a_shopkeeper_catches_a_pick_thrown_into_his_shop() {
    // she stands outside, in front of the door; he is at his post inside it
    for (near, inside) in [(true, false), (false, false), (true, true)] {
        let (mut w, shk) = store(0);
        let hero = w.player_id;
        if !inside {
            w.arena.actors[hero].coord = Coord::new_unchecked(21, 7);
            w.move_update(false);
        }
        w.arena.actors[shk].coord = POST;
        let to = match near {
            true => Coord::new_unchecked(POST.x, POST.y - 1),
            false => Coord::new_unchecked(POST.x, POST.y - 2),
        };
        let pick = floor(&mut w, K::PICK_AXE, 1, to);
        let caught = w.shkcatch(pick, to, &mut Vec::new());
        assert_eq!(caught, (near && !inside).then_some(shk));
        assert_eq!(w.minvent(shk).contains(&pick), caught.is_some());
    }
}

// C: shk.c doinvbill
#[test]
fn the_count_of_the_used_up_objects_of_the_bill() {
    let (mut w, shk) = store(0);
    assert_eq!(w.doinvbill(0), 0);
    let whole = carry(&mut w, K::PICK_AXE, 1);
    bill::on_bill(&mut w, shk, whole, 9);
    assert_eq!(w.doinvbill(0), 0);
    let part = carry(&mut w, K::DAGGER, 5);
    bill::on_bill(&mut w, shk, part, 4);
    w.arena.items[part].quantity = 3;
    assert_eq!(w.doinvbill(0), 1);
    let price = eshk(&mut w, shk).bill[1].price;
    eshk(&mut w, shk).debit = 7;
    assert_eq!(w.doinvbill(0), 2);
    // C: doinvbill(1), xprname: two of the daggers, the debt, the total
    let lines = w.used_up_window();
    assert_eq!(lines[..2], ["Unpaid articles already used up:", ""]);
    assert!(lines[2].starts_with("x - 2 "), "{lines:?}");
    assert!(!lines[2].contains("unpaid"), "{lines:?}");
    let row = |letter, name: &str, cost: i64| format!("{letter} - {name:<45} {cost:6} zorkmids");
    assert!(lines[2].ends_with(&format!("{:6} zorkmids", 2 * price)));
    let fees = row('$', "usage charges and/or other fees", 7);
    let total = row('*', "Total:", 2 * price + 7);
    assert_eq!(lines[3..], ["", &fees, "", &total]);
    assert_eq!(w.arena.items[part].quantity, 3);
}

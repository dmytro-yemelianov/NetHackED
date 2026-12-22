//! Card S1: the bill a shopkeeper leaves behind when the hero enters his shop while he
//! is away, C's `bill_p` of -1000 (`Eshk::bill_left`): `u_entered_shop` sets it
//! (shk.c:776), `after_shk_move` takes it up again when he is back (shk.c:5001-5008),
//! `replshk` (shk.c:282-285), `restshk` (shk.c:295) and `shkgone` (shk.c:262) carry or
//! clear it. The scene is shop-pay-leave's general store (see `shk_keeper_tests`).

use nethacked_arena::{ActorId, DLevel, ItemLocation};
use nethacked_data::{create_monster_record, ItemKindId as K, MonsterSpeciesId};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Coord, Direction};

use crate::m5c_query_tests::item;
use crate::shk_keeper_tests::{eshk, keeper, keeper_at_post, said, world_where, DOOR, POST};
#[allow(dead_code)]
#[path = "support/bill.rs"]
mod bill;
use bill::on_bill;

/// The hero a step outside the door, before she first enters; the keeper out of his
/// shop, two squares further down the corridor she came by.
fn keeper_away() -> (SimulationWorld, ActorId) {
    let outside = Coord::new_unchecked(21, 7);
    let mut w = world_where("shop-pay-leave", |w| w.hero_coord() == outside);
    let shk = keeper(&w);
    w.arena.actors[shk].coord = Coord::new_unchecked(21, 9);
    (w, shk)
}

/// C shk.c:770-781 and 4997-5007: entering the shop while its keeper is away, the hero
/// finds it deserted (shk.c:745-746) and leaves his bill behind; once he is back in his
/// shop, `after_shk_move` takes the bill up and computes her occupancy again
/// (`check_special_room(FALSE)`), so she enters his shop and he greets her (shk.c:820).
// C: shk.c after_shk_move
#[test]
fn a_keeper_back_in_his_shop_takes_up_the_bill_left_behind() {
    let (mut w, shk) = keeper_away();
    let events = w.step_player_action(ActionAst::Move(Direction::North));
    assert_eq!(w.hero_coord(), DOOR);
    assert!(
        said(&events).contains(&"This shop is deserted.".to_string()),
        "{events:?}"
    );
    assert!(eshk(&mut w, shk).bill_left);
    assert_eq!(w.hero_rooms.ushops, [0; 5]);
    // away from his shop, he keeps no bill
    let mut events = Vec::new();
    w.after_shk_move(shk, &mut events);
    assert!(events.is_empty(), "{events:?}");
    assert!(eshk(&mut w, shk).bill_left);
    w.arena.actors[shk].coord = POST;
    w.after_shk_move(shk, &mut events);
    assert!(!eshk(&mut w, shk).bill_left);
    assert_eq!(w.hero_rooms.ushops, [3, 0, 0, 0, 0]);
    let lines = said(&events);
    let welcome = lines
        .iter()
        .any(|l| l.contains("Welcome to Holmavik's general store!"));
    assert!(welcome, "{lines:?}");
    assert_eq!(eshk(&mut w, shk).visitct, 1);
}

/// C shk.c:753, 777-779: `empty_shops` keeps the shops the hero was in when she found
/// one deserted, so she is told once (shk.c:745-746) though each step in it enters it
/// again (`u.ushops[0] = '\0'`), and not again when she leaves it and comes back. The
/// keeper is held where he is, away from his shop.
// C: shk.c u_entered_shop
#[test]
fn the_hero_is_told_once_that_a_shop_is_deserted() {
    let (mut w, shk) = keeper_away();
    w.arena.actors[shk].mon.mcanmove = false;
    w.arena.actors[shk].mon.mfrozen = 100;
    let deserted = |events: &[nethacked_sim::GameEvent]| {
        let lines = said(events);
        lines
            .iter()
            .filter(|l| *l == "This shop is deserted.")
            .count()
    };
    use Direction::{North, South};
    let mut told = Vec::new();
    for (step, to) in [(North, 6), (North, 5), (South, 6), (South, 7), (North, 6)] {
        let events = w.step_player_action(ActionAst::Move(step));
        assert_eq!(w.hero_coord(), Coord::new_unchecked(21, to), "{events:?}");
        told.push(deserted(&events));
        if to < 7 {
            assert_eq!(w.hero_rooms.empty_shops, [3, 0, 0, 0, 0]);
        }
    }
    assert_eq!(told, [1, 0, 0, 0, 0]);
    assert!(eshk(&mut w, shk).bill_left);
}

/// C shk.c:280-285: a monster that replaces the keeper (`replmon`) is his shop's
/// resident; while the old keeper is in his shop and the hero in it, the new one has the
/// bill (`bill_p = &bill[0]`), none left behind; with the hero out of it, his stays.
// C: shk.c replshk
#[test]
fn a_replacing_keeper_is_the_resident_and_takes_the_bill() {
    for hero_in in [true, false] {
        let (mut w, shk) = keeper_at_post();
        let at = Coord::new_unchecked(20, 4);
        let rec = create_monster_record(MonsterSpeciesId::SHOPKEEPER, at, &mut w.rng.clone());
        let m2 = w.arena.spawn_actor(rec);
        let mut e2 = eshk(&mut w, shk).clone();
        e2.bill_left = true;
        w.arena.actors[m2].mon.isshk = true;
        w.arena.actors[m2].mon.eshk = Some(Box::new(e2));
        if !hero_in {
            w.hero_rooms.ushops = [0; 5];
        }
        w.replshk(shk, m2);
        assert_eq!(w.level.rooms[0].resident, Some(m2));
        assert_eq!(eshk(&mut w, m2).bill_left, !hero_in);
    }
}

/// C shk.c:290-305: a keeper restored with a bones level (`ghostly`) keeps his shop on
/// the hero's level and, angry at a customer who is not the hero, is pacified; a bill
/// he left behind stays left (`bill_p` of -1000 is kept, shk.c:295). Restored with his
/// own level, nothing changes.
// C: shk.c restshk
#[test]
fn a_bones_keeper_forgives_another_customer_and_keeps_his_bill_left() {
    for ghostly in [true, false] {
        let (mut w, shk) = keeper_at_post();
        let here = eshk(&mut w, shk).shoplevel;
        let e = eshk(&mut w, shk);
        e.customer = "Kiwi".into();
        e.bill_left = true;
        e.shoplevel = DLevel {
            dnum: here.dnum,
            dlevel: here.dlevel + 4,
        };
        w.arena.actors[shk].is_peaceful = false;
        w.restshk(shk, ghostly);
        assert_eq!(w.arena.actors[shk].is_peaceful, ghostly);
        let e = eshk(&mut w, shk);
        assert_eq!(e.shoplevel == here, ghostly);
        assert!(e.bill_left);
    }
}

/// C shk.c:258-262: when the keeper of the shop the hero stands in dies, his bill goes
/// (`setpaid`, `bill_p = 0`), and with it any bill left behind.
// C: shk.c shkgone
#[test]
fn a_dead_keeper_leaves_no_bill_behind() {
    let (mut w, shk) = keeper_at_post();
    let pack = ItemLocation::CarriedBy(w.player_id);
    let wand = item(&mut w, K::WAN_LIGHT, pack);
    on_bill(&mut w, shk, wand, 10);
    let used = item(&mut w, K::APPLE, ItemLocation::Limbo);
    w.level.billobjs.push(used);
    let e = eshk(&mut w, shk);
    e.bill_left = true;
    (e.debit, e.credit, e.loan) = (3, 4, 5);
    assert_eq!(e.billct(), 2, "the one she took at his post, and the wand");
    assert_ne!(w.hero_rooms.ushops[0], 0);
    w.shkgone(shk);
    let e = eshk(&mut w, shk);
    assert!(!e.bill_left && e.bill.is_empty());
    assert_eq!((e.debit, e.credit, e.loan), (0, 0, 0));
    assert!(!w.is_unpaid(wand) && w.level.billobjs.is_empty());
    assert_eq!(w.hero_rooms.ushops, [0; 5]);
    assert_eq!(w.level.rooms[0].resident, None);
}

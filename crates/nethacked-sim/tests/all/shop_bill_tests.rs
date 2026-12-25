//! The shopkeeper's bill (card B1), from C: a zap's usage fee goes on
//! `ESHK(shkp)->debit` (shk.c check_unpaid_usage), a wand used up keeps its
//! entry as a used-up object on `billobjs` (shk.c obfree), and the bill and
//! `billobjs` survive a save. The shop is made as `makerooms` and
//! `topologize` (mklev.c) make it, the keeper as `shkinit` (shknam.c).

use nethacked_arena::{ActorId, DLevel, Eshk, ItemId, ItemLocation, MCoord};
use nethacked_core::ActionAst;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_data::{create_item_record, create_monster_record, ItemKindId as K};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_dungeon::{Rect, Room, RoomType};
use nethacked_sim::{Attr, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, DoorState, Tile};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::sync::Arc;

#[allow(dead_code)]
#[path = "support/bill.rs"]
mod bill;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
use bill::on_bill;

/// `SIZE(currencies)` (invent.c).
const CURRENCIES: u32 = 21;

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// A shop (walls x 10..16, y 2..7, door at (10, 4)) with its keeper inside
/// the door, the hero inside it at (13, 4) with Cha 10.
fn shop() -> (SimulationWorld, ActorId) {
    let mut w = one_hero::new(11);
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.level.lit = Some(vec![
        vec![true; nethacked_types::ROWNO];
        nethacked_types::COLNO
    ]);
    let shop = Room {
        rtype: SHOPBASE,
        ..Room::new(Rect::new(10, 2, 6, 5), RoomType::Normal)
    };
    w.level.set_rooms(vec![shop]);
    let door = Tile::Door {
        state: DoorState::Open,
        trapped: false,
    };
    w.level.set_tile(at(10, 4), door);
    w.level.flags.has_shop = true;
    let rec = create_monster_record(M::SHOPKEEPER, at(11, 4), &mut w.rng.clone());
    let shk = w.arena.spawn_actor(rec);
    let uz = DLevel {
        dnum: w.current_branch as i16,
        dlevel: w.depth as i16,
    };
    let m = &mut w.arena.actors[shk];
    (m.mon.isshk, m.is_peaceful) = (true, true);
    let eshk = Eshk {
        shoproom: ROOMOFFSET as i8,
        shoplevel: uz,
        shk: MCoord { x: 11, y: 4 },
        shknam: "Izchak".into(),
        ..*Eshk::neweshk(m.mon.m_id)
    };
    m.mon.eshk = Some(Box::new(eshk));
    w.level.rooms[0].resident = Some(shk);
    let player = w.player_id;
    w.arena.actors[player].coord = at(13, 4);
    w.move_update(false); // C u.ushops
    w.progress.attr_base[nethacked_sim::progress::A_CHA] = 10;
    w.hero.base_hp = 1000;
    w.arena.actors[player].hp = 1000;
    (w, shk)
}

/// A carried, identified wand of light with `spe` charges, on `shk`'s bill
/// at its `get_cost`, as `addtobill` puts it there.
fn unpaid_wand(w: &mut SimulationWorld, shk: ActorId, spe: i8) -> ItemId {
    unpaid(w, shk, K::WAN_LIGHT, spe)
}

/// The same of any `kind`.
fn unpaid(w: &mut SimulationWorld, shk: ActorId, kind: K, spe: i8) -> ItemId {
    let hero = ItemLocation::CarriedBy(w.player_id);
    let mut wand = create_item_record(kind, hero, Buc::Uncursed);
    // seen, and an o_id that is not a multiple of 4: no oid_price_adjustment
    (wand.obj.dknown, wand.obj.o_id, wand.enchantment) = (true, 1, spe);
    let wand = w.arena.spawn_item(wand);
    w.arena.items[wand].obj.unpaid = true;
    let price = w.get_cost(wand, shk);
    let entry = nethacked_arena::BillX {
        bo_id: 1,
        price,
        bquan: 1,
        ..Default::default()
    };
    w.arena.actors[shk]
        .mon
        .eshk
        .as_mut()
        .unwrap()
        .bill
        .push(entry);
    wand
}

fn eshk(w: &SimulationWorld, shk: ActorId) -> &Eshk {
    w.arena.actors[shk].mon.eshk.as_deref().unwrap()
}

fn zap(w: &mut SimulationWorld) -> Vec<String> {
    let action = ActionAst::ZapWand {
        dir: Direction::North,
        energy: 999,
    };
    let events = w.step_player_action(action);
    events
        .into_iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text),
            _ => None,
        })
        .collect()
}

/// shk.c get_cost of the wand of light at Cha 10: `oc_cost * 4 / 3`, rounded.
fn wand_cost(w: &SimulationWorld) -> i64 {
    let base = i64::from(w.ruleset.item_by_id(K::WAN_LIGHT).unwrap().cost);
    (base * 4 * 10 / 3 + 5) / 10
}

// C: shk.c check_unpaid_usage, cost_per_charge: a wand with more than one
// charge costs a quarter of its price a zap, said and put on the debit.
#[test]
fn a_zap_of_an_unpaid_wand_goes_on_the_debit() {
    for (spe, fee) in [(1i8, 1i64), (4, 4)] {
        let (mut w, shk) = shop();
        let wand = unpaid_wand(&mut w, shk, spe);
        let fee = wand_cost(&w) / fee;
        let said = zap(&mut w);
        let line = format!("Usage fee, {fee} zorkmids.\"");
        assert!(
            said[0].starts_with('"') && said[0].ends_with(&line),
            "{said:?}"
        );
        assert_eq!(eshk(&w, shk).debit, fee);
        assert_eq!(w.arena.items[wand].enchantment, spe - 1);
        assert!(w.is_unpaid(wand), "still on the bill");
        assert_eq!(eshk(&w, shk).bill.len(), 1);
    }
}

// C: shk.c check_unpaid_usage: nothing is owed for a zap outside the shop.
#[test]
fn no_usage_fee_outside_the_shop() {
    let (mut w, shk) = shop();
    let wand = unpaid_wand(&mut w, shk, 4);
    let player = w.player_id;
    w.arena.actors[player].coord = at(20, 4);
    w.move_update(false);
    let said = zap(&mut w);
    assert!(!said.iter().any(|l| l.contains("Usage fee")), "{said:?}");
    assert_eq!(eshk(&w, shk).debit, 0);
    assert_eq!(w.arena.items[wand].enchantment, 3);
}

// C: zap.c dozap (a cancelled wand turns to dust), shk.c obfree: the entry
// stays on the bill, used up, and names the dust on `billobjs`.
#[test]
fn a_wand_turned_to_dust_stays_on_the_bill_used_up() {
    let (mut w, shk) = shop();
    let wand = unpaid_wand(&mut w, shk, -1);
    let said = zap(&mut w);
    assert!(!said.iter().any(|l| l.contains("Usage fee")), "{said:?}");
    assert!(!w.invent().contains(&wand));
    let bill = eshk(&w, shk).bill.clone();
    assert_eq!(bill.len(), 1);
    assert!(bill[0].useup);
    let dust = w.bp_to_obj(&bill[0]).expect("the used-up wand");
    assert_eq!(w.level.billobjs, [dust]);
    assert_eq!(w.arena.items[dust].obj.o_id, 1);
    assert!(!w.arena.items[dust].obj.unpaid);
    assert_eq!(w.addupbill(shk), bill[0].price);
}

// C: save.c savegamestate (`billobjs`), saveshk; restore.c: the bill and
// what it names come back as they were.
#[test]
fn a_bill_and_billobjs_survive_save() {
    let (mut w, shk) = shop();
    unpaid_wand(&mut w, shk, -1);
    zap(&mut w);
    let hero = ItemLocation::CarriedBy(w.player_id);
    let mut sword = create_item_record(K::LONG_SWORD, hero, Buc::Uncursed);
    (sword.obj.dknown, sword.obj.o_id) = (true, 5);
    let sword = w.arena.spawn_item(sword);
    w.arena.items[sword].obj.unpaid = true;
    let price = w.get_cost(sword, shk);
    let entry = nethacked_arena::BillX {
        bo_id: 5,
        price,
        bquan: 1,
        ..Default::default()
    };
    w.arena.actors[shk]
        .mon
        .eshk
        .as_mut()
        .unwrap()
        .bill
        .push(entry);
    let json = w.to_save_json().unwrap();
    let back = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    let back_shk = back.level.rooms[0].resident.unwrap();
    let bill = &eshk(&back, back_shk).bill;
    assert_eq!(*bill, eshk(&w, shk).bill);
    let ids: Vec<_> = bill
        .iter()
        .map(|bp| back.bp_to_obj(bp).map(|o| back.arena.items[o].obj.o_id))
        .collect();
    assert_eq!(ids, [Some(1), Some(5)]);
    assert_eq!(back.level.billobjs.len(), 1);
    assert!(back.is_unpaid(back.bp_to_obj(&bill[1]).unwrap()));
}

/// The shop with a new unpaid wand of light of `spe` charges, whose price in
/// the catalogue is `cost`.
fn wand_shop(cost: u32, spe: i8) -> (SimulationWorld, ActorId, ItemId) {
    let (mut w, shk) = shop();
    let mut rules = (*w.ruleset).clone();
    let light = rules.items.iter_mut().find(|d| d.id == Some(K::WAN_LIGHT));
    light.unwrap().cost = cost;
    w.ruleset = Arc::new(rules);
    let wand = unpaid_wand(&mut w, shk, spe);
    (w, shk, wand)
}

/// The world of a zap whose usage fee drew `draws`: the wand paid for, its
/// RNG advanced by them, and wisdom exercised by the last, `rn2(19)`.
fn paid_twin(w: &SimulationWorld, wand: ItemId, draws: &[u32]) -> SimulationWorld {
    let mut twin = w.clone();
    twin.arena.items[wand].obj.unpaid = false;
    let mut last = 0;
    for &n in draws {
        last = twin.rng.random_range(0..n);
    }
    if !draws.is_empty() && i64::from(last) > i64::from(w.acurr(Attr::Wis)) {
        twin.progress.attr_exercise[Attr::Wis.index()] += 1;
    }
    twin
}

/// The first seed from which `rn2(n)` for each `n` of `draws` gives `want`
/// (`None`: any).
fn seed(draws: &[u32], want: &[Option<u32>]) -> ChaCha8Rng {
    let fits = |rng: &ChaCha8Rng| {
        let mut rng = rng.clone();
        let mut rolls = draws.iter().map(|&n| rng.random_range(0..n));
        want.iter()
            .all(|w| rolls.next().is_some_and(|r| w.is_none_or(|w| w == r)))
    };
    let mut all = (0..1_000_000).map(ChaCha8Rng::seed_from_u64);
    all.find(fits).expect("bounded seed search")
}

// C: shk.c check_unpaid_usage: rn2(3), rn2(3), then exercise's rn2(19)
#[test]
fn a_usage_fee_says_hey_and_ahem_and_teaches() {
    for (hey, ahem) in [(0, 0), (0, 1), (1, 0), (2, 2)] {
        for wise in [0, 18] {
            let (mut w, shk, wand) = wand_shop(150, 4);
            w.rng = seed(&[3, 3, 19], &[Some(hey), Some(ahem), Some(wise)]);
            let mut twin = paid_twin(&w, wand, &[3, 3, 19]);
            let said = zap(&mut w);
            zap(&mut twin);
            let h = if hey == 0 { "Hey!  " } else { "" };
            let a = if ahem == 0 { "Ahem.  " } else { "" };
            assert_eq!(said[0], format!("\"{h}{a}Usage fee, 50 zorkmids.\""));
            assert_eq!(eshk(&w, shk).debit, 50);
            assert_eq!(w.rng, twin.rng, "{hey} {ahem} {wise}");
            assert_eq!(w.progress.attr_exercise, twin.progress.attr_exercise);
        }
    }
}

// C: invent.c currency: `Hallucination ? ROLL_FROM(currencies)`, between them
#[test]
fn a_hallucinating_hero_owes_another_currency() {
    let (mut w, shk, wand) = wand_shop(150, 4);
    w.hero.afflictions.transient.hallucinating = 100;
    // currencies[13] is the quatloo
    w.rng = seed(&[3, 3, CURRENCIES, 19], &[Some(1), Some(1), Some(13)]);
    let mut twin = paid_twin(&w, wand, &[3, 3, CURRENCIES, 19]);
    let said = zap(&mut w);
    zap(&mut twin);
    assert_eq!(said[0], "\"Usage fee, 50 quatloos.\"");
    assert_eq!(eshk(&w, shk).debit, 50);
    assert_eq!(w.rng, twin.rng);
}

// C: shk.c check_unpaid_usage (`cost_per_charge == 0`: no draw, no word), and
// currency(1)
#[test]
fn a_fee_of_nothing_is_silent_and_one_of_one_is_a_zorkmid() {
    // cost 2 at Cha 10 is 3, a quarter of it 0; cost 3 is 4
    for (cost, fee) in [(2, 0i64), (3, 1)] {
        let (mut w, shk, wand) = wand_shop(cost, 4);
        w.rng = seed(&[3, 3], &[Some(1), Some(1)]);
        let draws: &[u32] = if fee == 0 { &[] } else { &[3, 3, 19] };
        let mut twin = paid_twin(&w, wand, draws);
        let said = zap(&mut w);
        zap(&mut twin);
        let line = "\"Usage fee, 1 zorkmid.\"".to_string();
        assert_eq!(said.contains(&line), fee == 1, "{said:?}");
        assert_eq!(said.iter().any(|l| l.contains("fee")), fee == 1);
        assert_eq!(eshk(&w, shk).debit, fee);
        assert_eq!(w.rng, twin.rng);
    }
}

// C: shk.c check_unpaid_usage, `ESHK(shkp)->debit += tmp`; save.c, the eshk
#[test]
fn the_fees_add_up_and_survive_a_save() {
    let (mut w, shk, _) = wand_shop(150, 3);
    zap(&mut w);
    zap(&mut w); // two charges left: a quarter still
    assert_eq!(eshk(&w, shk).debit, 100);
    zap(&mut w); // the last one costs the whole price
    assert_eq!(eshk(&w, shk).debit, 300);
    let json = w.to_save_json().unwrap();
    let back = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    let back_shk = back.level.rooms[0].resident.unwrap();
    assert_eq!(eshk(&back, back_shk).debit, 300);
}

// C: shk.c check_unpaid_usage, `!inhishop(shkp)`
#[test]
fn a_keeper_out_of_his_shop_asks_no_fee() {
    let (mut w, shk, wand) = wand_shop(150, 4);
    w.arena.actors[shk].coord = at(20, 4);
    let mut twin = paid_twin(&w, wand, &[]);
    let said = zap(&mut w);
    zap(&mut twin);
    assert!(!said.iter().any(|l| l.contains("fee")), "{said:?}");
    assert_eq!(eshk(&w, shk).debit, 0);
    assert_eq!(w.rng, twin.rng);
}

// C: zap.c dozap: check_unpaid(obj) comes before the backfire's rn2(100)
#[test]
fn a_cursed_wand_is_charged_for_before_it_explodes() {
    let (mut w, shk, wand) = wand_shop(150, 4);
    w.arena.items[wand].buc = Buc::Cursed;
    w.rng = seed(&[3, 3, 19, 100], &[Some(1), Some(1), None, Some(0)]);
    let owed = w.addupbill(shk);
    let said = zap(&mut w);
    assert_eq!(said[0], "\"Usage fee, 50 zorkmids.\"");
    assert!(said[1].ends_with("suddenly explodes!"), "{said:?}");
    let e = eshk(&w, shk);
    assert!(e.debit == 50 && e.bill.len() == 1 && e.bill[0].useup);
    assert_eq!(w.level.billobjs, [wand]);
    assert_eq!(w.addupbill(shk), owed);
}

/// Three daggers in the pack on `shk`'s bill at 5 zorkmids each.
fn unpaid_daggers(w: &mut SimulationWorld, shk: ActorId) -> ItemId {
    let hero = ItemLocation::CarriedBy(w.player_id);
    let mut stack = create_item_record(K::DAGGER, hero, Buc::Uncursed);
    (stack.obj.dknown, stack.obj.o_id, stack.quantity) = (true, w.next_ident(), 3);
    let stack = w.arena.spawn_item(stack);
    on_bill(w, shk, stack, 5);
    stack
}

// C: shk.c bill_dummy_object, after mkobj.c splitobj's splitbill
#[test]
fn one_used_up_of_an_unpaid_stack_is_a_dummy_on_the_bill() {
    let (mut w, shk) = shop();
    let stack = unpaid_daggers(&mut w, shk);
    let one = w.splitobj(stack, 1);
    w.bill_dummy_object(one, &mut Vec::new());
    let mut entries: Vec<_> = eshk(&w, shk).bill.clone();
    entries.sort_by_key(|b| b.bquan);
    let shown: Vec<_> = entries
        .iter()
        .map(|b| (b.bquan, b.price, b.useup))
        .collect();
    assert_eq!(shown, [(1, 5, true), (2, 5, false)]);
    // the dagger in hand is the hero's now, its dummy is on billobjs
    assert!(!w.is_unpaid(one) && w.is_unpaid(stack));
    let dummy = w.bp_to_obj(&entries[0]).unwrap();
    assert_ne!(dummy, one);
    assert_eq!(w.level.billobjs, [dummy]);
    assert_eq!(w.addupbill(shk), 15);
}

// C: shk.c stolen_value: `peaceful` is a debt, otherwise the shop is robbed
#[test]
fn stolen_goods_are_a_debt_to_a_calm_keeper_and_robbery_to_the_other() {
    for peaceful in [true, false] {
        let (mut w, shk) = shop();
        let stack = unpaid_daggers(&mut w, shk);
        let mut ev = Vec::new();
        let here = w.hero_coord();
        assert_eq!(w.stolen_value(stack, here, peaceful, false, &mut ev), 15);
        let e = eshk(&w, shk);
        let (debit, robbed) = if peaceful { (15, 0) } else { (0, 15) };
        assert_eq!((e.debit, e.robbed), (debit, robbed));
        assert_eq!(e.following, !peaceful, "hot_pursuit");
        assert!(e.bill.is_empty() && !w.is_unpaid(stack));
        assert_eq!(w.arena.actors[shk].is_peaceful, peaceful);
        let name = &w.arena.actors[w.player_id].name;
        let line = match peaceful {
            true => "You owe Izchak 15 zorkmids for them!".to_string(),
            false => format!("Izchak booms: \"{name}, you are a thief!\""),
        };
        let line = GameEvent::LogMessage { text: line };
        assert!(ev.contains(&line), "{ev:?}");
    }
}

// C: do_name.c oname of fountain.c dipfountain, `alter_cost(obj, 0L)`
#[test]
fn excalibur_costs_more_than_the_sword_it_was() {
    let (mut base, shk) = shop();
    let fountain = Tile::Fountain {
        looted: false,
        warned: false,
        blessed: false,
    };
    base.level.set_tile(at(13, 4), fountain);
    let hero = base.player_id;
    base.arena.actors[hero].level = 5;
    base.arena.actors[hero].alignment = nethacked_types::Alignment::Lawful;
    let sword = unpaid(&mut base, shk, K::LONG_SWORD, 0);
    let before = eshk(&base, shk).bill[0].price;
    let pack = base.arena.items_carried_by(hero);
    let dip = ActionAst::Dip {
        item_index: Some(pack.iter().position(|i| *i == sword).unwrap()),
        potion: None, // she is asked
    };
    let after = (0..400).find_map(|seed| {
        let mut w = base.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        w.step_player_action(dip.clone());
        w.step_player_action(ActionAst::Answer(nethacked_core::Reply::Yes));
        let made = w.arena.items[sword].artifact_id.is_some();
        made.then(|| (eshk(&w, shk).bill[0].price, w.get_cost(sword, shk)))
    });
    let (price, cost) = after.expect("one in thirty");
    assert!(price > before);
    assert_eq!(price, cost);
}

// C: zap.c fracture_rock: she breaks a boulder that is the shop's
#[test]
fn a_shops_boulder_that_she_breaks_is_a_debt() {
    let (mut w, shk) = shop();
    let boulder = create_item_record(K::BOULDER, ItemLocation::Floor(at(13, 5)), Buc::Uncursed);
    let boulder = w.arena.spawn_item(boulder);
    let mine = crate::by_zap_tests::wand(&mut w, K::WAN_STRIKING, true);
    let events = crate::by_zap_tests::zap(&mut w, mine, Direction::South);
    let said = crate::y1_form_tests::pack_hero::lines(&events);
    let broke = said
        .iter()
        .position(|l| l == "You fracture Izchak's boulder.");
    let owes = said.iter().position(|l| l.contains("for it!"));
    assert!(broke.is_some() && broke < owes, "{said:?}");
    assert!(eshk(&w, shk).debit > 0);
    assert!(w.arena.items[boulder].quantity > 1, "it is rocks now");
}

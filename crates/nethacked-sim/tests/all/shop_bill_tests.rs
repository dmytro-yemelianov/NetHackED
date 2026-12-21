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
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, DoorState, Tile};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// A shop (walls x 10..16, y 2..7, door at (10, 4)) with its keeper inside
/// the door, the hero inside it at (13, 4) with Cha 10.
fn shop() -> (SimulationWorld, ActorId) {
    let mut w = one_hero::new(11);
    w.level.sq.clear();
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
    let hero = ItemLocation::CarriedBy(w.player_id);
    let mut wand = create_item_record(K::WAN_LIGHT, hero, Buc::Uncursed);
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

//! A shopkeeper with a bill, for the tests of what the bill does: the
//! keeper as `shkinit` (shknam.c) leaves him, the entries as
//! `add_one_tobill` (shk.c) writes them.

use nethacked_arena::{ActorId, BillX, Eshk, ItemId};
use nethacked_data::{create_monster_record, MonsterSpeciesId as M};
use nethacked_dungeon::room::{rtype::SHOPBASE, ROOMOFFSET};
use nethacked_dungeon::{Rect, Room, RoomType};
use nethacked_sim::SimulationWorld;
use nethacked_types::Coord;

/// A peaceful shopkeeper at `at`, with an empty bill.
pub fn shopkeeper(w: &mut SimulationWorld, at: Coord) -> ActorId {
    let rec = create_monster_record(M::SHOPKEEPER, at, &mut w.rng.clone());
    let shk = w.arena.spawn_actor(rec);
    let m = &mut w.arena.actors[shk];
    m.mon.isshk = true;
    m.is_peaceful = true;
    m.mon.eshk = Some(Eshk::neweshk(m.mon.m_id));
    shk
}

/// The hero in a shop of `shk`'s: the room around her square numbered as
/// `topologize` (mklev.c) numbers it, `shk` its resident, and C's
/// `u.ushops` as `move_update` (shk.c) sets it, which `unpaid_cost` reads.
pub fn in_shop(w: &mut SimulationWorld, shk: ActorId) {
    let c = w.arena.actors[w.player_id].coord;
    let walls = Rect::new(c.x - 2, c.y - 2, 4, 4);
    let shop = Room {
        rtype: SHOPBASE,
        ..Room::new(walls, RoomType::Normal)
    };
    w.level.sq.clear();
    w.level.set_rooms(vec![shop]);
    w.level.rooms[0].resident = Some(shk);
    let eshk = w.arena.actors[shk].mon.eshk.as_mut().expect("a shopkeeper");
    eshk.shoproom = ROOMOFFSET as i8;
    w.move_update(false);
}

/// `obj`, all of it, on `shk`'s bill at `price` a unit. An object with no
/// `o_id` yet gets one no other object has.
pub fn on_bill(w: &mut SimulationWorld, shk: ActorId, obj: ItemId, price: i64) {
    let next = w
        .arena
        .items
        .values()
        .map(|i| i.obj.o_id)
        .max()
        .unwrap_or(0)
        + 1;
    let item = &mut w.arena.items[obj];
    if item.obj.o_id == 0 {
        item.obj.o_id = next;
    }
    item.obj.unpaid = true;
    let entry = BillX {
        bo_id: item.obj.o_id,
        price,
        bquan: i64::from(item.quantity),
        ..BillX::default()
    };
    let eshk = w.arena.actors[shk].mon.eshk.as_mut().expect("a shopkeeper");
    eshk.bill.push(entry);
}

/// The entries of `shk`'s bill.
pub fn bill(w: &SimulationWorld, shk: ActorId) -> Vec<BillX> {
    w.arena.actors[shk]
        .mon
        .eshk
        .as_ref()
        .map_or(Vec::new(), |e| e.bill.clone())
}

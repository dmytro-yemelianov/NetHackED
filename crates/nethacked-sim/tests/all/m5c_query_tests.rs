//! M5c's questions about shops, temples and vaults (card H0). X2's scenes
//! are not in this lane yet, so each scene is built from C's rules: the
//! rooms are made as `makerooms` does and topologized as `topologize`
//! (mklev.c:1597) does, the shopkeeper set up as `shkinit` (shknam.c), the
//! priest as `priestini` (priest.c).

use nethacked_arena::{ActorId, BillX, DLevel, Epri, Eshk, ItemId, ItemLocation, MCoord};
use nethacked_data::{create_monster_record, ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::room::rtype::{SHOPBASE, TEMPLE, VAULT};
use nethacked_dungeon::room::{NO_ROOM, ROOMOFFSET};
use nethacked_dungeon::{Rect, Room, RoomType};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Alignment, Buc, Coord, DoorState, Tile};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// The shop's room number: room 0 plus C's `ROOMOFFSET`.
const SHOP: u8 = ROOMOFFSET;
/// The temple's.
const TEMPLE_NO: u8 = ROOMOFFSET + 1;
/// The vault's.
const VAULT_NO: u8 = ROOMOFFSET + 2;

pub(crate) fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// C `u.uz`.
fn uz(w: &SimulationWorld) -> DLevel {
    DLevel {
        dnum: w.current_branch as i16,
        dlevel: w.depth as i16,
    }
}

/// A shop (walls x 10..16, y 2..7, door at (10, 4)), a temple (walls x
/// 30..36, y 2..7, altar at (33, 4)) and a vault (walls x 50..53, y 2..5),
/// topologized in C's order.
pub(crate) fn scene() -> SimulationWorld {
    let mut w = one_hero::new(11);
    let room = |x, y, wd, h, rtype| Room {
        rtype,
        ..Room::new(Rect::new(x, y, wd, h), RoomType::Normal)
    };
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    let hero = w.player_id;
    w.arena.actors.retain(|id, _| id == hero);
    w.level.set_rooms(vec![
        room(10, 2, 6, 5, SHOPBASE),
        room(30, 2, 6, 5, TEMPLE),
        room(50, 2, 3, 3, VAULT),
    ]);
    let door = Tile::Door {
        state: DoorState::Open,
        trapped: false,
    };
    w.level.set_tile(at(10, 4), door);
    w.level.set_tile(at(33, 4), Tile::shrine(Alignment::Lawful));
    w.level.flags.has_shop = true;
    // the hero's rooms of the level made before (C goto_level's check_special_room(TRUE))
    w.move_update(true);
    w
}

pub(crate) fn spawn(w: &mut SimulationWorld, species: M, c: Coord) -> ActorId {
    let rec = create_monster_record(species, c, &mut w.rng.clone());
    w.arena.spawn_actor(rec)
}

/// C `shkinit`: the keeper stands inside the door of his shop.
pub(crate) fn keeper(w: &mut SimulationWorld, name: &str) -> ActorId {
    let shk = spawn(w, M::SHOPKEEPER, at(11, 4));
    let uz = uz(w);
    let m = &mut w.arena.actors[shk];
    m.mon.isshk = true;
    m.is_peaceful = true;
    let eshk = Eshk {
        shoproom: SHOP as i8,
        shoplevel: uz,
        shk: MCoord { x: 11, y: 4 },
        shknam: name.into(),
        ..*Eshk::neweshk(m.mon.m_id)
    };
    m.mon.eshk = Some(Box::new(eshk));
    w.level.rooms[0].resident = Some(shk);
    shk
}

/// C `priestini`: a lawful priest beside the altar of the temple.
pub(crate) fn priest(w: &mut SimulationWorld) -> ActorId {
    let p = spawn(w, M::ALIGNED_CLERIC, at(32, 4));
    let uz = uz(w);
    let m = &mut w.arena.actors[p];
    m.mon.ispriest = true;
    m.is_peaceful = true;
    m.mon.epri = Some(Epri {
        shroom: TEMPLE_NO as i8,
        shrlevel: uz,
        shralign: 1,
        shrpos: MCoord { x: 33, y: 4 },
        ..Epri::newepri(m.mon.m_id)
    });
    w.level.rooms[1].resident = Some(p);
    p
}

pub(crate) fn item(w: &mut SimulationWorld, kind: K, location: ItemLocation) -> ItemId {
    let mut rec = w
        .ruleset
        .create_item_record_by_id(kind, location, Buc::Uncursed);
    let rec = rec.as_mut().expect("an item");
    rec.obj.o_id = w.next_ident(); // C mksobj: o_id = next_ident()
    w.arena.spawn_item(rec.clone())
}

pub(crate) fn lines(events: &[GameEvent]) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(text).collect()
}

// C: hack.c in_rooms, shk.c inside_shop
#[test]
fn a_square_on_the_shop_wall_is_in_the_shop() {
    let w = scene();
    let (wall, inside, out) = (at(16, 5), at(13, 5), at(20, 5));
    assert_eq!(w.in_rooms(wall, SHOPBASE), vec![SHOP]);
    assert_eq!(w.in_rooms(wall, TEMPLE), Vec::<u8>::new());
    assert_eq!(w.in_rooms(inside, 0), vec![SHOP]);
    assert_eq!(w.in_rooms(out, 0), Vec::<u8>::new());
    // inside_shop leaves out the wall and the door
    assert_eq!(w.inside_shop(wall), NO_ROOM);
    assert_eq!(w.inside_shop(at(10, 4)), NO_ROOM);
    assert_eq!(w.inside_shop(inside), SHOP);
}

// C: hack.c:3510-3532, the rooms around a shared wall, the last found first
#[test]
fn a_shared_wall_names_the_last_room_first() {
    let mut w = one_hero::new(11);
    w.level.sq.clear();
    let normal = Room::new(Rect::new(6, 2, 4, 4), RoomType::Normal);
    let shop = Room::new(Rect::new(10, 2, 4, 4), RoomType::Shop);
    w.level.set_rooms(vec![normal, shop]);
    assert_eq!(w.in_rooms(at(10, 4), 0), vec![ROOMOFFSET + 1, ROOMOFFSET]);
    assert_eq!(w.in_rooms(at(10, 4), SHOPBASE), vec![ROOMOFFSET + 1]);
    assert_eq!(w.in_rooms(at(9, 6), SHOPBASE), Vec::<u8>::new());
}

// C: shk.c costly_spot, costly_adjacent, shop_keeper, inhishop
#[test]
fn the_door_is_not_costly() {
    let mut w = scene();
    let shk = keeper(&mut w, "Izchak");
    assert_eq!(w.shop_keeper(SHOP), Some(shk));
    assert!(w.inhishop(shk));
    let (door, by_door, goods) = (at(10, 4), at(11, 4), at(13, 5));
    assert!(!w.costly_spot(door), "the door");
    assert!(!w.costly_spot(by_door), "the keeper's own square");
    assert!(w.costly_spot(goods));
    assert!(w.costly_adjacent(Some(shk), door));
    assert!(w.costly_adjacent(Some(shk), by_door));
    assert!(!w.costly_adjacent(Some(shk), goods));
    // out of his shop he keeps none of it
    w.arena.actors[shk].coord = at(20, 5);
    assert!(!w.inhishop(shk) && !w.costly_spot(goods));
}

// C: shknam.c shkname, shkname_is_pname, is_izchak; shk.c shk_your
#[test]
fn the_keeper_owns_what_lies_for_sale() {
    let mut w = scene();
    let shk = keeper(&mut w, "Izchak");
    assert_eq!(w.shkname(shk), "Izchak");
    // outside of town, Izchak becomes just an ordinary shopkeeper
    assert!(!w.is_izchak(shk, false) && !w.shkname_is_pname(shk));
    let dagger = item(&mut w, K::DAGGER, ItemLocation::Floor(at(13, 5)));
    assert_eq!(w.shk_your(dagger), "Izchak's ");
    assert_eq!(w.shk_your_cap(dagger), "Izchak's ");
    let outside = item(&mut w, K::DAGGER, ItemLocation::Floor(at(20, 5)));
    assert_eq!(w.shk_your(outside), "the ");
    let hero = ItemLocation::CarriedBy(w.player_id);
    let mine = item(&mut w, K::DAGGER, hero);
    assert_eq!(w.shk_your(mine), "your ");
}

// C: shk.c onbill, onshopbill; invent.c count_unpaid, count_contents, o_on
#[test]
fn unpaid_goods_are_counted_in_their_sack() {
    let mut w = scene();
    let shk = keeper(&mut w, "Izchak");
    let hero = ItemLocation::CarriedBy(w.player_id);
    let sack = item(&mut w, K::SACK, hero);
    let a = item(&mut w, K::DAGGER, ItemLocation::InContainer(sack));
    let b = item(&mut w, K::ARROW, ItemLocation::InContainer(sack));
    w.arena.items[a].obj.unpaid = true;
    assert_eq!(w.count_unpaid(&[sack]), 1);
    w.arena.items[sack].obj.unpaid = true;
    assert_eq!(w.count_unpaid(&[sack]), 2);
    let o_id = w.arena.items[b].obj.o_id;
    assert_eq!(w.o_on(o_id, &[sack]), Some(b));
    assert_eq!(w.o_on(o_id, &[a]), None);
    let bo_id = w.arena.items[a].obj.o_id;
    let entry = BillX {
        bo_id,
        price: 4,
        bquan: 1,
        ..BillX::default()
    };
    w.arena.actors[shk]
        .mon
        .eshk
        .as_mut()
        .unwrap()
        .bill
        .push(entry);
    assert_eq!(w.onbill(a, Some(shk), true), Some(0));
    assert!(w.onshopbill(a, Some(shk), true));
    assert_eq!(w.onbill(b, Some(shk), true), None);
}

// C: priest.c temple_occupied, histemple_at, inhistemple, findpriest, has_shrine
#[test]
fn a_priest_in_his_temple_is_found() {
    let mut w = scene();
    let p = priest(&mut w);
    assert_eq!(w.temple_occupied(&[SHOP, TEMPLE_NO]), TEMPLE_NO);
    assert_eq!(w.temple_occupied(&[SHOP]), 0);
    assert!(w.histemple_at(Some(p), at(31, 3)));
    assert!(w.has_shrine(Some(p)) && w.inhistemple(Some(p)));
    assert_eq!(w.findpriest(TEMPLE_NO), Some(p));
    // the altar of another god is no shrine of his
    // nor an altar of his own that is no shrine
    for other in [
        Tile::shrine(Alignment::Chaotic),
        Tile::altar(Alignment::Lawful),
    ] {
        w.level.set_tile(at(33, 4), other);
        assert!(!w.has_shrine(Some(p)) && !w.inhistemple(Some(p)));
    }
    assert_eq!(w.findpriest(TEMPLE_NO), Some(p), "findpriest asks no altar");
    w.arena.actors[p].coord = at(20, 5);
    assert_eq!(w.findpriest(TEMPLE_NO), None);
}

// C: hack.c move_update
#[test]
fn stepping_into_a_shop_enters_it_and_out_leaves_it() {
    let mut w = scene();
    let hero = w.player_id;
    w.arena.actors[hero].coord = at(13, 5);
    w.move_update(false);
    assert_eq!(w.hero_rooms.urooms, [SHOP, 0, 0, 0, 0]);
    assert_eq!(w.hero_rooms.uentered, [SHOP, 0, 0, 0, 0]);
    assert_eq!(w.hero_rooms.ushops, [SHOP, 0, 0, 0, 0]);
    assert_eq!(w.hero_rooms.ushops_entered, [SHOP, 0, 0, 0, 0]);
    w.arena.actors[hero].coord = at(12, 5);
    w.move_update(false);
    assert_eq!(w.hero_rooms.uentered, [0; 5]);
    assert_eq!(w.hero_rooms.ushops_entered, [0; 5]);
    w.arena.actors[hero].coord = at(20, 5);
    w.move_update(false);
    assert_eq!(w.hero_rooms.ushops, [0; 5]);
    assert_eq!(w.hero_rooms.ushops_left, [SHOP, 0, 0, 0, 0]);
    w.arena.actors[hero].coord = at(13, 5);
    w.move_update(false);
    w.move_update(true);
    assert_eq!(w.hero_rooms.ushops, [0; 5]);
    assert_eq!(w.hero_rooms.ushops_left, [SHOP, 0, 0, 0, 0]);
}

// C: vault.c vault_occupied, in_fcorridor; mkroom.c search_special
#[test]
fn the_vault_is_found_among_the_rooms() {
    let mut w = scene();
    assert_eq!(w.vault_occupied(&[SHOP, VAULT_NO]), VAULT_NO);
    assert_eq!(w.vault_occupied(&[TEMPLE_NO]), 0);
    assert_eq!(w.search_special(VAULT), Some(2));
    assert_eq!(w.search_special(-2), Some(0), "C ANY_SHOP");
    assert_eq!(w.search_special(-1), Some(0), "C ANY_TYPE");
    assert!(w.inside_room(2, at(50, 2)) && !w.inside_room(2, at(54, 2)));
    let shk = keeper(&mut w, "Izchak");
    assert!(!w.in_fcorridor(shk, at(20, 5)), "no guard");
}

// C: mon.c angry_guards, pacify_guards
#[test]
fn a_sleeping_guard_wakes_up_angry() {
    let mut w = scene();
    let c = w.hero_coord();
    let guard = spawn(&mut w, M::WATCHMAN, at(c.x + 1, c.y));
    w.arena.actors[guard].is_peaceful = true;
    w.arena.actors[guard].mon.msleeping = true;
    let mut events = Vec::new();
    assert!(w.angry_guards(false, &mut events));
    let said = lines(&events);
    assert_eq!(
        said.first().map(String::as_str),
        Some("The guard wakes up.")
    );
    let m = &w.arena.actors[guard];
    assert!(!m.is_peaceful && !m.mon.msleeping);
    assert!(!w.angry_guards(false, &mut Vec::new()), "none is peaceful");
    w.pacify_guards();
    assert!(w.arena.actors[guard].is_peaceful);
    let mut quiet = Vec::new();
    assert!(w.angry_guards(true, &mut quiet));
    assert!(lines(&quiet).is_empty());
}

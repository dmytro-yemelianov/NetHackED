//! M5c L3: the shops and temples of `mklev`: their keepers, doors and goods, against the
//! shops of C's traces.

use nethacked_arena::{ActorId, ActorSex, ItemId, ItemLocation, MApType};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::*;
use nethacked_dungeon::{DungeonLevel, Rect, Room, RoomType};
use nethacked_sim::oracle::{self, Loader, TraceEvent};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Alignment, BranchId, Coord, DoorState, Tile};

/// A trace whose hero stands in a shop of each type C has, and that type.
const SHOPS: [(&str, i8); 12] = [
    ("shop-general", SHOPBASE),
    ("shop-armor", ARMORSHOP),
    ("shop-scroll", SCROLLSHOP),
    ("shop-potion", POTIONSHOP),
    ("shop-weapon", WEAPONSHOP),
    ("shop-food", FOODSHOP),
    ("shop-ring", RINGSHOP),
    ("shop-wand", WANDSHOP),
    ("shop-tool", TOOLSHOP),
    ("shop-book", BOOKSHOP),
    ("shop-health", FODDERSHOP),
    ("shop-candle", CANDLESHOP),
];

fn keepers(w: &SimulationWorld) -> Vec<ActorId> {
    let shk = |&(_, a): &(ActorId, &nethacked_arena::ActorRecord)| a.mon.isshk;
    w.arena
        .actors
        .iter()
        .filter(shk)
        .map(|(id, _)| id)
        .collect()
}

/// What lies on the floor of the level's first room.
fn goods(w: &SimulationWorld) -> Vec<(ItemId, Coord)> {
    let on_floor = |(id, i): (ItemId, &nethacked_arena::ItemRecord)| match i.location {
        ItemLocation::Floor(at) if w.level.roomno(at) == 3 => Some((id, at)),
        _ => None,
    };
    w.arena.items.iter().filter_map(on_floor).collect()
}

/// The world of trace `name` with its keeper gone and its shop empty.
fn emptied(name: &str) -> (SimulationWorld, nethacked_arena::ActorRecord) {
    let t = oracle::load(name);
    let mut l = Loader::new(&t);
    let state = |e: &&TraceEvent| matches!(e, TraceEvent::State { .. });
    let begins = |e: &TraceEvent| matches!(e, TraceEvent::State { tag, .. } if tag == "level");
    let first = t.events.iter().position(begins).expect("a level");
    t.events[first..].iter().take_while(state).for_each(|e| {
        l.apply_event(e);
    });
    l.end_group();
    let mut w = l.world;
    let c = w.arena.actors.remove(keepers(&w)[0]).expect("C's keeper");
    let hero = w.player_id;
    w.arena.actors.retain(|id, _| id == hero);
    for (id, _) in goods(&w) {
        w.arena.items.remove(id);
    }
    w.seed = t.header["now"].parse().unwrap(); // C ubirthday
    w.ident = c.mon.m_id;
    (w, c)
}

// C: shknam.c shkinit, nameshk, stock_room
#[test]
fn a_shop_of_each_type_has_c_keeper_and_goods_of_its_type() {
    for (name, rtype) in SHOPS {
        let (mut w, c) = emptied(name);
        assert_eq!(w.level.rooms[0].rtype, rtype, "{name}");
        w.stock_room(i32::from(rtype - SHOPBASE), 0, &mut Vec::new());
        let shk = keepers(&w);
        assert_eq!(shk.len(), 1, "{name}");
        let m = &w.arena.actors[shk[0]];
        let (got, exp) = (m.mon.eshk.as_ref().unwrap(), c.mon.eshk.as_ref().unwrap());
        assert_eq!(
            (got.shk, got.shd, got.shoptype, got.shoproom, &got.shoplevel),
            (exp.shk, exp.shd, exp.shoptype, exp.shoproom, &exp.shoplevel),
            "{name}"
        );
        // just inside the door
        assert_eq!((m.coord.x as i16, m.coord.y as i16), (exp.shk.x, exp.shk.y));
        assert!(m.is_peaceful && !m.mon.msleeping);
        assert_eq!(w.level.rooms[0].resident, Some(shk[0]));
        // a tool shop's keeper has a name by chance (rn2)
        if rtype != TOOLSHOP {
            assert_eq!(got.shknam, exp.shknam, "{name}");
            assert_eq!(m.sex, c.sex, "{name}");
        }
        assert!(w.level.flags.has_shop);
        // every square but the row by the door has goods, or a mimic
        let stock = goods(&w);
        let r = w.level.rooms[0].rect;
        for x in r.x1 + 1..r.x2 {
            for y in r.y1 + 1..r.y2 {
                let at = Coord::new_unchecked(x, y);
                let by_door = y + 1 == exp.shd.y as usize;
                let mimic = w
                    .arena
                    .actors
                    .values()
                    .any(|a| a.coord == at && a.mon.m_ap_type != MApType::Nothing);
                let full = mimic || stock.iter().any(|(_, c)| *c == at);
                assert_eq!(full, !by_door, "{name} {at:?}");
            }
        }
        // the first book of a bookstore is its novel
        let novels = stock
            .iter()
            .filter(|(id, _)| w.otyp(*id) == Some(K::SPE_NOVEL));
        let first = matches!(rtype, SCROLLSHOP | BOOKSHOP);
        assert_eq!(novels.count(), usize::from(first), "{name}");
        for (id, _) in stock {
            let what = w.arena.items[id].name.clone();
            assert!(w.saleable(shk[0], id), "{name} sells {what}");
        }
    }
}

/// A level with one room, whose floor is 5 by 3, and its one door in the south wall.
fn one_room(door: Tile) -> (SimulationWorld, Coord) {
    let mut w = SimulationWorld::new_with_seed(5);
    let hero = w.player_id;
    w.arena.actors.retain(|id, _| id == hero);
    w.level = DungeonLevel::new_solid(Tile::Stone);
    for x in 10..=14 {
        for y in 5..=7 {
            w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
        }
    }
    let at = Coord::new_unchecked(12, 8);
    w.level.set_tile(at, door);
    w.level.doors = vec![at];
    let mut room = Room::new(Rect::new(9, 4, 6, 4), RoomType::Normal);
    room.doorct = 1;
    w.level.set_rooms(vec![room]);
    w.level.nroom = 1;
    w.arena.actors[hero].coord = Coord::new_unchecked(60, 15);
    (w, at)
}

fn door(state: DoorState, trapped: bool) -> Tile {
    Tile::Door { state, trapped }
}

// C: mkroom.c mkshop, invalid_shop_shape
#[test]
fn a_room_with_one_door_and_no_stairs_is_a_shop() {
    let shop = |f: &dyn Fn(&mut SimulationWorld)| {
        let (mut w, _) = one_room(door(DoorState::Closed, false));
        f(&mut w);
        w.do_mkroom(i32::from(SHOPBASE), &mut Vec::new());
        w.level.rooms[0].rtype >= SHOPBASE
    };
    assert!(shop(&|_| ()));
    assert!(!shop(&|w| w.level.rooms[0].doorct = 2));
    // the keeper inside the door could step to one square only
    let stone = |x, y| (Coord::new_unchecked(x, y), Tile::Stone);
    assert!(!shop(&|w| {
        for (c, t) in [(11, 7), (13, 7), (11, 6), (13, 6)].map(|(x, y)| stone(x, y)) {
            w.level.set_tile(c, t);
        }
    }));
}

// C: shknam.c stock_room
#[test]
fn a_shops_door_is_whole_and_a_locked_one_has_a_notice() {
    use DoorState::{Closed, Locked, NoDoor, Open};
    let sdoor = |locked, trapped| Tile::SecretDoor { locked, trapped };
    for (before, after, notice) in [
        (door(NoDoor, false), door(Open, false), false),
        (door(Closed, false), door(Closed, false), false),
        (door(Closed, true), door(Locked, false), true),
        (door(Locked, false), door(Locked, false), true),
        (sdoor(false, false), door(Closed, false), false),
        (sdoor(false, true), door(Locked, false), true),
        (sdoor(true, true), door(Locked, false), true),
    ] {
        let (mut w, at) = one_room(before.clone());
        w.level.rooms[0].rtype = SHOPBASE;
        w.stock_room(0, 0, &mut Vec::new());
        assert_eq!(*w.level.get_tile(at), after, "{before:?}");
        let out = Coord::new_unchecked(at.x, at.y + 1);
        let text = w.level.get_engraving(out).map(|e| e.text.as_str());
        assert_eq!(text, notice.then_some("Closed for inventory"), "{before:?}");
        if notice {
            assert_eq!(*w.level.get_tile(out), Tile::Corr);
        }
    }
}

// C: mkroom.c mktemple, shrine_pos; priest.c priestini
#[test]
fn a_temple_has_its_altar_in_the_middle_and_its_priest_next_to_it() {
    let (mut w, _) = one_room(door(DoorState::Closed, false));
    w.do_mkroom(i32::from(TEMPLE), &mut Vec::new());
    assert_eq!(w.level.rooms[0].rtype, TEMPLE);
    assert!(w.level.flags.has_temple);
    let shrine = Coord::new_unchecked(12, 6);
    let Tile::Altar {
        align,
        shrine: true,
        sanctum: false,
    } = *w.level.get_tile(shrine)
    else {
        panic!("no shrine in the middle");
    };
    let priest = w.findpriest(3).expect("the priest in his temple");
    assert!(w.inhistemple(Some(priest)));
    let m = &w.arena.actors[priest];
    assert!(m.is_peaceful && m.coord != shrine);
    assert!(m.coord.x.abs_diff(12) <= 1 && m.coord.y.abs_diff(6) <= 1);
    let god = match align {
        Alignment::Chaotic => -1,
        Alignment::Neutral => 0,
        _ => 1,
    };
    assert_eq!(m.mon.epri.as_ref().unwrap().shralign, god);
    let books = w.arena.items_carried_by(priest).into_iter();
    let books = books.filter(|&i| w.arena.items[i].class == nethacked_types::ItemClass::Spellbook);
    assert!((2..=4).contains(&books.count()));
}

// C: shknam.c nameshk ("special-case minetown lighting shk"); the engine's town
#[test]
fn minetown_has_two_shops_with_doors_and_a_temple() {
    let mut w = SimulationWorld::new_with_seed(7);
    (w.current_branch, w.depth) = (BranchId::GnomishMines, 3);
    w.unpack_or_generate_level(BranchId::GnomishMines, 3);
    let shks = keepers(&w);
    assert_eq!(shks.len(), 2);
    for &shk in &shks {
        assert!(w.inhishop(shk));
        let e = w.arena.actors[shk].mon.eshk.as_ref().unwrap();
        let shd = Coord::new_unchecked(e.shd.x as usize, e.shd.y as usize);
        assert_eq!(*w.level.get_tile(shd), door(DoorState::Open, false));
    }
    let izchak = shks.iter().find(|&&s| w.shkname(s) == "Izchak");
    let izchak = &w.arena.actors[*izchak.expect("the lighting store's")];
    assert_eq!(izchak.sex, Some(ActorSex::Male));
    let shop = izchak.mon.eshk.as_ref().unwrap().shoptype;
    assert_eq!(shop, i32::from(CANDLESHOP));
    let priests = w.arena.actors.keys().filter(|&a| w.inhistemple(Some(a)));
    assert_eq!(priests.count(), 1);
}

/// The engine's Amulet on the first level below the fourth: C has none there, so the shops,
/// temples and vaults of the level are not its place.
#[test]
fn the_engines_amulet_lies_in_an_ordinary_room() {
    let mut special = 0;
    for seed in 1..=40 {
        let mut w = SimulationWorld::new_with_seed(seed);
        (w.current_branch, w.depth) = (BranchId::DungeonsOfDoom, 5);
        w.unpack_or_generate_level(BranchId::DungeonsOfDoom, 5);
        let ordinary = |r: &Room| matches!(r.rtype, OROOM | THEMEROOM);
        special += usize::from(!w.level.rooms.last().is_some_and(ordinary));
        let amulet = (w.arena.items.values()).find_map(|i| match i.location {
            ItemLocation::Floor(at) if i.name == "Amulet of Yendor" => Some(at),
            _ => None,
        });
        let at = amulet.expect("the Amulet");
        let room = w.level.rooms.iter().rfind(|r| ordinary(r)).unwrap();
        assert_eq!(at, room.center(), "seed {seed}");
    }
    assert!(special > 0, "no level ends with a special room");
}

// C: end.c done_in_by
#[test]
fn the_shopkeeper_who_kills_the_hero_is_named() {
    let (mut w, _) = one_room(door(DoorState::Closed, false));
    w.level.rooms[0].rtype = SHOPBASE;
    w.stock_room(0, 0, &mut Vec::new());
    let shk = keepers(&w)[0];
    let hero = w.player_id;
    w.arena.actors[hero].coord = Coord::new_unchecked(12, 6);
    w.arena.actors[shk].is_peaceful = false;
    for id in w.arena.items_carried_by(shk) {
        w.arena.items.remove(id); // no wand of his kills her
    }
    for _ in 0..100 {
        w.arena.actors[hero].hp = 1;
        w.step_menu_requested(ActionAst::Search);
        if w.game_end().is_some() {
            break;
        }
    }
    let ms = w.arena.actors[shk].sex == Some(ActorSex::Female);
    let honorific = match w.shkname_is_pname(shk) {
        true => "",
        false if ms => "Ms. ",
        false => "Mr. ",
    };
    // the record keeps no comma (C topten.c formatkiller)
    let line = format!("killed by {honorific}{}; the shopkeeper", w.shkname(shk));
    assert_eq!(w.killer_text(), Some(line));
}

//! M5a C2: which monster (C makemon.c `rndmonst`, `mkclass`), what a mimic
//! looks like and how one becomes two, by the oracle's calls and by the sheet.

use std::collections::{BTreeMap, BTreeSet};

use nethacked_arena::{ActorId, MApType};
use nethacked_data::symbols::cmap;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, ObjIdx};
use nethacked_dungeon::room::Rect;
use nethacked_dungeon::{Room, RoomType};
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::{ClassPick, SimulationWorld};
use nethacked_types::{Alignment, BranchId, Coord, DoorState, ItemClass, Tile, WallType};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[path = "support/pack.rs"]
mod pack;
use pack::hero;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// Where a mimic is made: inside the room, far from the hero.
const THERE: Coord = Coord::new_unchecked(40, 10);

fn index(w: &SimulationWorld, species: M) -> usize {
    let mut all = w.ruleset.monsters.iter();
    all.position(|d| d.id == Some(species)).unwrap()
}

fn id(w: &SimulationWorld, m: usize) -> M {
    w.ruleset.monsters[m].id.unwrap()
}

fn seeded(seed: u64) -> SimulationWorld {
    let mut w = hero();
    w.rng = ChaCha8Rng::seed_from_u64(seed);
    w
}

// ---- which one ----

// C: makemon.c rndmonst_adj, uncommon, G_GONE
#[test]
fn the_random_choice_never_returns_an_extinct_species() {
    let mut w = seeded(1);
    let before: Vec<usize> = (0..500).filter_map(|_| w.rndmonst()).collect();
    let before: BTreeSet<M> = before.into_iter().map(|m| id(&w, m)).collect();
    assert!(before.contains(&M::JACKAL) && before.contains(&M::NEWT));
    w.extinct.extend([M::JACKAL, M::NEWT]);
    for _ in 0..500 {
        let m = w.rndmonst().unwrap();
        assert!(!w.extinct.contains(&id(&w, m)));
    }
    let all: Vec<M> = w.ruleset.monsters.iter().filter_map(|d| d.id).collect();
    w.extinct.extend(all);
    assert_eq!(w.rndmonst(), None, "nothing is left");
}

// C: mkobj.c rndmonnum_adj asks rndmonst
#[test]
fn a_random_corpse_is_never_of_an_extinct_species() {
    let mut w = seeded(2);
    let corpses = |w: &mut SimulationWorld| {
        let mut of = BTreeSet::new();
        for _ in 0..400 {
            let corpse = w.mksobj(K::CORPSE, true, false);
            let species = w.arena.items.remove(corpse).unwrap().corpse_species;
            of.insert(format!("{species:?}"));
        }
        of
    };
    let has = |of: &BTreeSet<String>, name| of.iter().any(|s| s.contains(name));
    assert!(has(&corpses(&mut w), "JACKAL"));
    w.extinct.insert(M::JACKAL);
    assert!(!has(&corpses(&mut w), "JACKAL"));
}

// C: makemon.c mkclass_aligned, mk_gen_ok
#[test]
fn the_choice_by_class_never_returns_a_genocided_species() {
    let mut w = seeded(3);
    w.depth = 20;
    let classes = |w: &mut SimulationWorld, spc: ClassPick| {
        let many = (0..400).filter_map(|_| w.mkclass('L', spc));
        let many: Vec<usize> = many.collect();
        many.into_iter().map(|m| id(w, m)).collect::<BTreeSet<M>>()
    };
    let none = ClassPick::default();
    assert_eq!(
        classes(&mut w, none),
        BTreeSet::from([M::LICH, M::DEMILICH])
    );
    let registry = &mut w.genocide_registry.genocided_species;
    registry.insert("lich".into());
    w.extinct.insert(M::DEMILICH);
    let left = classes(&mut w, none);
    assert!(
        !left.contains(&M::LICH) && !left.contains(&M::DEMILICH),
        "{left:?}"
    );
    let ignore = ClassPick {
        ignore: true,
        ..none
    };
    assert!(classes(&mut w, ignore).contains(&M::LICH));
    w.genocide_registry.genocided_classes.insert('L');
    assert_eq!(classes(&mut w, none), BTreeSet::new());
}

// C: makemon.c mkclass_aligned, makemon.c:1911 rn2(9) || class == S_LICH
#[test]
fn a_lich_of_gehennom_keeps_to_gehennom_and_a_demon_not_always() {
    let mut w = seeded(4);
    let chosen = |w: &mut SimulationWorld, class, spc: ClassPick, align| {
        let many = (0..2000).filter_map(|_| w.mkclass_aligned(class, spc, align));
        let many: Vec<usize> = many.collect();
        many.into_iter().map(|m| id(w, m)).collect::<BTreeSet<M>>()
    };
    w.depth = 29;
    w.arena.actors[w.player_id].level = 30;
    let any = ClassPick::default();
    assert!(!chosen(&mut w, 'L', any, None).contains(&M::ARCH_LICH));
    let demons = chosen(&mut w, '&', any, None);
    assert!(demons.contains(&M::PIT_FIEND), "{demons:?}");
    assert!(!demons.contains(&M::ORCUS), "a unique one");
    // C ndemon: of one alignment
    let lawful = chosen(&mut w, '&', any, Some(1));
    let of = |m: &M| w.ruleset.monster_by_id(*m).unwrap().maligntyp;
    assert!(
        !lawful.is_empty() && lawful.iter().all(|m| of(m) > 0),
        "{lawful:?}"
    );
    // C sp_lev.c: G_NOGEN asks for those that never come by chance
    let nogen = ClassPick { nogen: true, ..any };
    assert_eq!(chosen(&mut w, ';', any, None), BTreeSet::new());
    assert!(chosen(&mut w, ';', nogen, None).contains(&M::GIANT_EEL));
    w.current_branch = BranchId::Gehennom;
    assert!(chosen(&mut w, 'L', any, None).contains(&M::ARCH_LICH));
}

// C: makemon.c mkclass_aligned, the bias for a beginner
#[test]
fn a_beginner_gets_the_weaker_of_a_class() {
    let mut w = seeded(5);
    (w.depth, w.arena.actors[w.player_id].level) = (1, 1);
    let mut count = BTreeMap::new();
    for _ in 0..1000 {
        let m = w.mkclass('o', ClassPick::default()).unwrap();
        *count.entry(id(&w, m)).or_insert(0) += 1;
    }
    // one much too strong ends the choice every other time
    let n = |m: M| count.get(&m).copied().unwrap_or(0);
    assert!(n(M::GOBLIN) > n(M::HOBGOBLIN) && n(M::HOBGOBLIN) > n(M::HILL_ORC));
    assert!(n(M::HILL_ORC) > n(M::URUK_HAI) && n(M::URUK_HAI) > n(M::ORC_CAPTAIN));
}

// ---- what a mimic looks like ----

/// The hero's level with one room of this kind around [`THERE`].
fn room_of(kind: RoomType) -> SimulationWorld {
    let mut w = hero();
    let rect = Rect {
        x1: 35,
        y1: 6,
        x2: 45,
        y2: 14,
    };
    w.level.set_rooms(vec![Room::new(rect, kind)]);
    w
}

/// What `n` new mimics at [`THERE`] look like, and whose body.
fn mimics(w: &mut SimulationWorld, n: usize) -> Vec<(MApType, u32, Option<i32>)> {
    let species = index(w, M::GIANT_MIMIC);
    let one = |_| {
        let mon = w.makemon(Some(species), Some(THERE), MmFlags::NONE, &mut Vec::new());
        let m = w.arena.actors.remove(mon.unwrap()).unwrap().mon;
        (m.m_ap_type, m.mappearance, m.mcorpsenm)
    };
    (0..n).map(one).collect()
}

fn object(kind: K) -> (MApType, u32) {
    (MApType::Object, u32::from(kind.obj_index().c_otyp()))
}

const STRANGE: (MApType, u32) = (MApType::Object, 0);

// C: makemon.c set_mimic_sym, makemon.c:2459 rn2(10) >= depth(&u.uz)
#[test]
fn near_the_surface_a_shop_mimic_is_mostly_a_strange_object() {
    let mut w = room_of(RoomType::Shop);
    w.depth = 1;
    let all = mimics(&mut w, 1000);
    let strange = all.iter().filter(|m| (m.0, m.1) == STRANGE).count();
    assert!((870..950).contains(&strange), "nine in ten: {strange}");
}

// C: makemon.c set_mimic_sym, makemon.c:2472 rn2(SIZE(syms) - 2) + 2
#[test]
fn a_deep_shop_mimic_is_an_object_never_furniture() {
    let mut w = room_of(RoomType::Shop);
    w.depth = 20;
    let all = mimics(&mut w, 1000);
    assert!(all.iter().all(|m| m.0 == MApType::Object));
    // two in fifteen are a strange object still
    let kinds = all.iter().filter_map(|m| ObjIdx::from_c_otyp(m.1 as u16));
    let class = |i| format!("{:?}", nethacked_data::objclass(i).class);
    let classes: BTreeSet<_> = kinds.map(class).collect();
    for class in [
        ItemClass::Ring,
        ItemClass::Food,
        ItemClass::Gem,
        ItemClass::Coin,
    ] {
        assert!(
            classes.contains(&format!("{class:?}")),
            "{class:?}: {classes:?}"
        );
    }
}

// C: makemon.c set_mimic_sym, makemon.c:2420-2437
#[test]
fn a_mimic_in_a_doorway_is_a_door() {
    for (left, door) in [(true, cmap::S_hcdoor), (false, cmap::S_vcdoor)] {
        let mut w = room_of(RoomType::Normal);
        let wall = Coord::new_unchecked(THERE.x - 1, THERE.y);
        w.level.set_tile(
            THERE,
            Tile::Door {
                state: DoorState::NoDoor,
                trapped: false,
            },
        );
        w.level.set_tile(wall, Tile::wall(left));
        let all = mimics(&mut w, 5);
        assert!(
            all.iter()
                .all(|m| *m == (MApType::Furniture, door as u32, None)),
            "{all:?}"
        );
    }
}

// C: makemon.c set_mimic_sym, makemon.c:2429-2438: the walls that connect from the left
#[test]
fn a_mimic_beside_a_corner_or_a_tee_is_the_door_of_its_wall() {
    let door_beside = |w: &mut SimulationWorld| {
        let state = DoorState::Closed;
        let trapped = false;
        w.level.set_tile(THERE, Tile::Door { state, trapped });
        mimics(w, 1)[0].1 as usize
    };
    let left = Coord::new_unchecked(THERE.x - 1, THERE.y);
    let connects = [2, 3, 5, 7, 8, 9, 11]; // rm.h: all but VWALL, TRCORNER, BRCORNER, TLWALL
    for typ in 1..=11 {
        let typ_of = WallType::from_typ(typ).unwrap();
        let mut w = room_of(RoomType::Normal);
        w.level.set_tile(left, Tile::Wall { typ: typ_of });
        let door = match connects.contains(&typ) {
            true => cmap::S_hcdoor,
            false => cmap::S_vcdoor,
        };
        assert_eq!(door_beside(&mut w), door, "{typ_of:?}");
    }
    // the upright corners of an ordinary room: C's TLCORNER, then its TRCORNER
    for (wall_beyond, door) in [(false, cmap::S_hcdoor), (true, cmap::S_vcdoor)] {
        let mut w = room_of(RoomType::Normal);
        w.level.set_tile(left, Tile::VWALL);
        w.level.sq.entry(left).or_default().horizontal = true;
        let beyond = Coord::new_unchecked(left.x - 1, left.y);
        w.level.sq.entry(beyond).or_default().horizontal = wall_beyond;
        assert_eq!(door_beside(&mut w), door, "{wall_beyond}");
    }
}

// C: makemon.c set_mimic_sym, makemon.c:2411, 2439-2457, 2537
#[test]
fn a_mimic_takes_the_shape_of_its_place() {
    // the object it lies on
    let mut w = room_of(RoomType::Shop);
    pack::floor(&mut w, K::DAGGER, 1, THERE);
    assert!(mimics(&mut w, 5)
        .iter()
        .all(|m| (m.0, m.1) == object(K::DAGGER)));
    // a corridor
    let mut w = hero();
    assert!(mimics(&mut w, 5)
        .iter()
        .all(|m| (m.0, m.1) == object(K::BOULDER)));
    // a maze
    w.current_branch = BranchId::Gehennom;
    let shapes: BTreeSet<u32> = mimics(&mut w, 50).iter().map(|m| m.1).collect();
    assert_eq!(
        shapes,
        BTreeSet::from([object(K::STATUE).1, object(K::BOULDER).1])
    );
    // a temple: the altar of some god, AM_CHAOTIC, AM_NEUTRAL or AM_LAWFUL
    let mut w = room_of(RoomType::Temple {
        alignment: Alignment::Neutral,
    });
    let altars = mimics(&mut w, 50);
    assert!(altars
        .iter()
        .all(|m| (m.0, m.1) == (MApType::Furniture, cmap::S_altar as u32)));
    let gods: BTreeSet<_> = altars.iter().filter_map(|m| m.2).collect();
    assert_eq!(gods, BTreeSet::from([1, 2, 4]));
    // an ordinary room: anything
    let mut w = room_of(RoomType::Normal);
    let all = mimics(&mut w, 500);
    assert!(all.iter().any(|m| m.0 == MApType::Furniture));
    assert!(all.iter().any(|m| (m.0, m.1) == STRANGE));
}

// C: makemon.c set_mimic_sym, makemon.c:2515-2545 MCORPSENM
#[test]
fn a_mimicked_corpse_is_of_some_species() {
    let mut w = hero();
    w.current_branch = BranchId::Gehennom;
    let statue = object(K::STATUE).1;
    for (_, shape, body) in mimics(&mut w, 50) {
        assert_eq!(body.is_some(), shape == statue);
    }
    let mut w = room_of(RoomType::Normal);
    pack::floor(&mut w, K::SLIME_MOLD, 1, THERE);
    assert!(mimics(&mut w, 3).iter().all(|m| m.2 == Some(1)));
}

// C: makemon.c set_mimic_sym, makemon.c:2402 Protection_from_shape_changers
#[test]
fn under_protection_a_mimic_stays_itself() {
    let mut w = room_of(RoomType::Shop);
    w.set_intrinsic(nethacked_data::Prop::ProtFromShapeChangers, 1);
    assert!(mimics(&mut w, 3).iter().all(|m| m.0 == MApType::Nothing));
}

// ---- one becomes two ----

fn pudding(hp: u32) -> (SimulationWorld, ActorId) {
    let mut w = seeded(7);
    let species = index(&w, M::BROWN_PUDDING);
    let mon = w.makemon(Some(species), Some(THERE), MmFlags::NONE, &mut Vec::new());
    let mon = mon.unwrap();
    let m = &mut w.arena.actors[mon];
    (m.hp, m.max_hp, m.is_peaceful) = (hp, 20, false);
    (w, mon)
}

// C: makemon.c clone_mon
#[test]
fn a_clone_takes_half_of_the_hit_points_and_stands_next_to_it() {
    let (mut w, mon) = pudding(15);
    let thing = w.mksobj(K::DAGGER, false, false);
    w.mpickobj(mon, thing, &mut Vec::new());
    w.arena.actors[mon].mon.mtrapped = true;
    let clone = w.clone_mon(mon, None, true, &mut Vec::new()).unwrap();
    let (old, new) = (&w.arena.actors[mon], &w.arena.actors[clone]);
    assert_eq!((old.hp, new.hp), (8, 7), "the odd point stays");
    assert_eq!((old.max_hp, new.max_hp), (20, 20));
    let far = |a: Coord, b: Coord| a.x.abs_diff(b.x).max(a.y.abs_diff(b.y));
    assert_eq!(far(old.coord, new.coord), 1);
    assert!(new.mon.mcloned && !new.mon.mtrapped && old.mon.mtrapped);
    assert_ne!(new.mon.m_id, old.mon.m_id);
    assert!(w.arena.items_carried_by(clone).is_empty());
}

// C: makemon.c clone_mon, makemon.c:847, 853
#[test]
fn a_weak_or_extinct_one_has_no_clone() {
    let (mut w, mon) = pudding(1);
    assert_eq!(w.clone_mon(mon, None, true, &mut Vec::new()), None);
    let (mut w, mon) = pudding(10);
    w.extinct.insert(M::BROWN_PUDDING);
    assert_eq!(w.clone_mon(mon, None, true, &mut Vec::new()), None);
    w.extinct.clear();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Stone);
    assert_eq!(
        w.clone_mon(mon, None, true, &mut Vec::new()),
        None,
        "no room"
    );
}

// C: makemon.c clone_mon, makemon.c:906-920 rn2(max(2 + u.uluck, 2))
#[test]
fn a_clone_of_a_friend_may_be_a_foe() {
    let peaceful = |luck, mon_moving| {
        let mut n = 0;
        for seed in 0..200 {
            let (mut w, mon) = pudding(10);
            w.rng = ChaCha8Rng::seed_from_u64(seed);
            w.player_luck = luck;
            w.arena.actors[mon].is_peaceful = true;
            let clone = w.clone_mon(mon, None, mon_moving, &mut Vec::new());
            n += usize::from(w.arena.actors[clone.unwrap()].is_peaceful);
        }
        n
    };
    assert_eq!(peaceful(0, true), 200, "not by the hero's deed");
    assert!((80..120).contains(&peaceful(0, false)));
    assert!(
        (80..120).contains(&peaceful(-5, false)),
        "no worse than even"
    );
    assert!((170..200).contains(&peaceful(8, false)), "nine in ten");
}

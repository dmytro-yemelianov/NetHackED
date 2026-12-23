//! What an ordinary room holds beside its random objects (C mklev.c `fill_ordinary_room`):
//! its gold, statue and box, the food on the level of the Mines' stairs and the supply chest.

use super::room_item_tests::{bare_room, made, objects, one_square, tape, SQUARE};
use super::*;
use nethacked_arena::ItemRecord;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId, ObjIdx};
use nethacked_types::{Buc, ItemClass, Tile};

type Draws = [(&'static str, i64, i64)];

/// `next_ident` of a new object.
const IDENT: (&str, i64, i64) = ("rnd", 2, 1);

/// The objects of the one room of the Dungeons' level `depth` when it is filled with C's
/// `draws` up to its box; then it has no graffiti and no random object.
fn filled(mut w: SimulationWorld, depth: usize, bonus: bool, draws: &Draws) -> Made {
    (w.current_branch, w.depth, w.in_mklev) = (BranchId::DungeonsOfDoom, depth, true);
    let rest = [("rn2", 27 + 3 * depth as i64, 1), ("rn2", 3, 1)];
    w.attach_tape(tape(&[draws, &rest].concat()));
    w.fill_ordinary_room(0, bonus, &mut Vec::new());
    assert_eq!(w.tape_left(), 0);
    let items = objects(&w);
    Made { w, items }
}

struct Made {
    w: SimulationWorld,
    items: Vec<(ItemId, ItemRecord)>,
}

impl Made {
    fn kinds(&self) -> Vec<K> {
        let kind = |(id, _): &(ItemId, _)| self.w.otyp(*id).unwrap();
        self.items.iter().map(kind).collect()
    }
}

// C: mklev.c fill_ordinary_room; mkobj.c mkgold
#[test]
fn a_rooms_gold_is_of_the_levels_amount() {
    let mut start = bare_room(1).to_vec();
    start[2].2 = 0;
    // 1 + rnd(level_difficulty() + 2) * rnd(30 / 11)
    let gold = [&SQUARE[..], &[("rnd", 2, 2), ("rnd", 3, 3), IDENT]].concat();
    start.splice(3..3, gold);
    start.push(("rn2", 2, 1)); // no box
    let made = filled(one_square(Tile::Room), 1, false, &start);
    let [(_, it)] = &made.items[..] else {
        panic!("{:?}", made.items);
    };
    assert_eq!((it.class, it.quantity), (ItemClass::Coin, 7));
}

// C: mklev.c fill_ordinary_room; mkobj.c mkcorpstat, mksobj
#[test]
fn a_rooms_statue_is_of_a_monster_of_the_level() {
    let mut w = one_square(Tile::Room);
    let jackal = MonsterSpeciesId::JACKAL;
    let mut rules = (*w.ruleset).clone();
    for def in &mut rules.monsters {
        (def.frequency, def.maligntyp) = (u32::from(def.id == Some(jackal)), 0);
        if def.id != Some(jackal) {
            def.gen_flags.push("nogen".into());
        }
    }
    w.ruleset = std::sync::Arc::new(rules);
    let mut draws = bare_room(1).to_vec();
    draws[7].2 = 0;
    draws.extend(SQUARE);
    // rndmonnum; no spellbook: rn2(10) > 10; its sex; no box
    draws.extend([
        IDENT,
        ("rn2", 1, 0),
        ("rn2", 10, 9),
        ("rn2", 2, 0),
        ("rn2", 2, 1),
    ]);
    let made = filled(w, 1, false, &draws);
    assert_eq!(made.kinds(), [K::STATUE]);
    let of = made.w.corpsenm(made.items[0].0).unwrap();
    assert_eq!(made.w.ruleset.monsters[of].id, Some(jackal));
}

// C: mklev.c fill_ordinary_room: `rn2(3) ? LARGE_BOX : CHEST`
#[test]
fn a_rooms_box_is_large_twice_as_often_as_a_chest() {
    for (roll, kind, locked, most) in [
        (0, K::CHEST, 1, 7),
        (0, K::CHEST, 0, 5),
        (1, K::LARGE_BOX, 1, 5),
        (2, K::LARGE_BOX, 0, 3),
    ] {
        let mut draws = bare_room(1).to_vec();
        draws.push(("rn2", 2, 0));
        draws.extend(SQUARE);
        // no trap, and empty (mkbox_cnts)
        draws.extend([("rn2", 3, roll), IDENT, ("rn2", 5, locked), ("rn2", 10, 1)]);
        draws.push(("rn2", most + 1, 0));
        let made = filled(one_square(Tile::Room), 1, false, &draws);
        assert_eq!(made.kinds(), [kind]);
        assert_eq!(made.items[0].1.locked, locked != 0);
    }
}

// C: mklev.c fill_ordinary_room (bonus_items)
#[test]
fn the_level_of_the_mines_stairs_has_food() {
    let mut w = one_square(Tile::Room);
    made::made(&mut w);
    let mines = BranchId::GnomishMines as i16;
    let to_mines = |b: &&crate::dungeon::Branch| b.end2.dnum == mines;
    let depth = w
        .dungeon
        .branches
        .iter()
        .find(to_mines)
        .unwrap()
        .end1
        .dlevel as usize;
    let picks: [(&Draws, K); 3] = [
        (&[("rn2", 5, 2)], K::FOOD_RATION),
        (&[("rn2", 5, 3), ("rn2", 2, 1)], K::CRAM_RATION),
        (&[("rn2", 5, 3), ("rn2", 2, 0)], K::LEMBAS_WAFER),
    ];
    for (pick, kind) in picks {
        let mut draws = bare_room(depth as i64).to_vec();
        draws.extend(SQUARE);
        draws.extend(pick);
        // two of it (mksobj_init); the room may have a box beside it
        draws.extend([IDENT, ("rn2", 6, 0), ("rn2", 2, 1)]);
        let made = filled(w.clone(), depth, true, &draws);
        assert_eq!(made.kinds(), [kind]);
        assert_eq!(made.items[0].1.quantity, 2);
    }
}

/// `mkobj(SPBOOK_no_NOVEL)` that makes `book`: `rnd_class` over the chances of the spellbooks
/// up to blank paper, its id, neither blessed nor cursed.
fn book(w: &SimulationWorld, book: K) -> [(&'static str, i64, i64); 3] {
    let of_class = |i: &ObjIdx| w.objects.row(*i).class == ItemClass::Spellbook;
    let chances = |end: K| {
        let books = ObjIdx::all().filter(of_class);
        let books = books.take_while(|&i| i != end.obj_index());
        books.map(|i| i64::from(w.oc_prob_at(i))).sum::<i64>()
    };
    [
        ("rnd", chances(K::SPE_NOVEL), chances(book) + 1),
        IDENT,
        ("rn2", 17, 1),
    ]
}

// C: mklev.c fill_ordinary_room (supply_chest)
#[test]
fn a_supply_chest_has_a_thing_that_is_not_cursed_and_a_low_spellbook() {
    let w = one_square(Tile::Room);
    let mut draws = bare_room(1).to_vec();
    draws.extend(SQUARE);
    draws.extend([
        ("rn2", 3, 1), // above the Oracle, two times in three
        ("rn2", 3, 1), // a chest
        IDENT,
        ("rn2", 6, 5), // locked
        ("rn2", 2, 0), // of supply_items[]
        ("rn2", 9, 3), // enchant weapon
        IDENT,
        ("rn2", 4, 0),
        ("rn2", 2, 0), // cursed: another without a roll
        ("rn2", 2, 1), // a potion of healing
        IDENT,
        ("rn2", 4, 1),
        ("rn2", 2, 1), // two of them
        ("rn2", 5, 1), // enough
        ("rn2", 3, 1), // and any object
        ("rn2", 10, 7),
    ]);
    // the lowest level of four, the first of its level: 4, 7, 1, 1
    for kind in [
        K::SPE_FIREBALL,
        K::SPE_FINGER_OF_DEATH,
        K::SPE_HEALING,
        K::SPE_PROTECTION,
    ] {
        draws.extend(book(&w, kind));
    }
    // no roll for the room's box
    let made = filled(w, 1, true, &draws);
    let kinds = [
        K::CHEST,
        K::SCR_ENCHANT_WEAPON,
        K::POT_HEALING,
        K::SPE_HEALING,
    ];
    assert_eq!(made.kinds(), kinds);
    let (chest, it) = &made.items[0];
    assert!(it.locked && !it.trapped);
    let inside = ItemLocation::InContainer(*chest);
    assert!(made.items[1..].iter().all(|(_, i)| i.location == inside));
    let state = |n: usize| (made.items[n].1.buc, made.items[n].1.quantity);
    assert_eq!(state(1), (Buc::Cursed, 1));
    assert_eq!(state(2), (Buc::Uncursed, 2));
    // the two potions weigh 20 each (objects.h POTION)
    assert_eq!(made.items[2].1.weight, 40);
}

// C: mklev.c fill_ordinary_room (supply_chest)
#[test]
fn a_supply_chest_may_be_an_open_large_box_with_one_potion() {
    let mut draws = bare_room(1).to_vec();
    draws.extend(SQUARE);
    draws.extend([
        ("rn2", 3, 2),
        ("rn2", 3, 0), // a large box
        IDENT,
        ("rn2", 6, 0), // open
        ("rn2", 2, 1), // healing
        IDENT,
        ("rn2", 4, 1),
        ("rn2", 2, 0), // one
        ("rn2", 5, 1),
        ("rn2", 3, 0), // no more
    ]);
    let made = filled(one_square(Tile::Room), 1, true, &draws);
    assert_eq!(made.kinds(), [K::LARGE_BOX, K::POT_HEALING]);
    assert!(!made.items[0].1.locked);
    assert_eq!(made.items[1].1.quantity, 1);
}

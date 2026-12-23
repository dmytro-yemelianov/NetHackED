//! The rooms' random objects take C's draws (C `fill_ordinary_room`,
//! `mkobj`).

use super::*;
use crate::oracle::Draw;
use nethacked_arena::ItemRecord;
use nethacked_data::CharacterConfig;
use nethacked_types::{Buc, Coord, ItemClass};

#[allow(clippy::duplicate_mod)] // each includer names its own
#[path = "../../../tests/all/support/made.rs"]
mod made;

const SPOT: (usize, usize) = (3, 4);

/// The draws `func(arg)=result`, as C logs them.
pub(super) fn tape(draws: &[(&str, i64, i64)]) -> Vec<Draw> {
    let draw = |&(func, arg, result): &(&str, i64, i64)| Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: "test mkobj.c:0".into(),
    };
    draws.iter().map(draw).collect()
}

/// A Wizard on a level that is one room of one square of `tile`.
pub(super) fn one_square(tile: Tile) -> SimulationWorld {
    let config = CharacterConfig {
        role: nethacked_data::RoleId::Wizard,
        ..CharacterConfig::default()
    };
    let mut w = SimulationWorld::new_with_character(1, config);
    for (id, _) in w.arena.items.clone().iter() {
        w.arena.items.remove(id);
    }
    let walls = nethacked_dungeon::Rect::new(SPOT.0 - 1, SPOT.1 - 1, 2, 2);
    let room = nethacked_dungeon::Room::new(walls, nethacked_dungeon::RoomType::Normal);
    w.level = nethacked_dungeon::DungeonLevel::new_solid(tile);
    w.level.set_rooms(vec![room]);
    w.level.nroom = 1;
    w
}

/// `fill_ordinary_room` of the one room on the first level of `branch`, where nothing comes
/// before its random objects: `draws` are theirs, after the first one's square.
// C: mklev.c fill_ordinary_room
pub(super) fn fill(w: &mut SimulationWorld, branch: BranchId, draws: &[(&str, i64, i64)]) {
    (w.current_branch, w.depth, w.in_mklev) = (branch, 1, true);
    let depth = i64::from(w.cur_depth());
    let mut all = bare_room(depth).to_vec();
    all.extend([
        ("rn2", 2, 1),              // no box: 5 / 2 of one room
        ("rn2", 27 + 3 * depth, 1), // no graffiti
        ("rn2", 3, 0),              // the room has an object
    ]);
    all.extend(SQUARE);
    all.extend(draws);
    w.attach_tape(tape(&all));
    w.fill_ordinary_room(0, false, &mut Vec::new());
    assert_eq!(w.tape_left(), 0);
}

/// The draws of a room that gets nothing before its bonus item (mklev.c:973-1006).
pub(super) fn bare_room(depth: i64) -> [(&'static str, i64, i64); 8] {
    [
        ("rn2", 3, 1),              // no sleeper
        ("rn2", 8, 1),              // no trap
        ("rn2", 3, 1),              // no gold
        ("rn2", 10, 1),             // no fountain
        ("rn2", 60, 1),             // no sink
        ("rn2", 60, 1),             // no altar
        ("rn2", 80 - 2 * depth, 1), // no grave
        ("rn2", 20, 1),             // no statue
    ]
}

/// `somexyspace` of the one square.
pub(super) const SQUARE: [(&str, i64, i64); 2] = [("rn2", 1, 0), ("rn2", 1, 0)];

/// The world's objects by number: in the order they were made.
pub(super) fn objects(w: &SimulationWorld) -> Vec<(ItemId, ItemRecord)> {
    let items = w.arena.items.iter().map(|(id, i)| (id, i.clone()));
    let mut items: Vec<_> = items.collect();
    items.sort_by_key(|(_, i)| i.obj.o_id);
    items
}

/// The first level of `branch` as it is made.
pub(super) fn first(branch: BranchId) -> Birthplace {
    Birthplace {
        branch,
        depth: 1,
        in_mklev: true,
    }
}

/// C's `rnd(total)` that gives `kind` in its class: one more than the
/// chances of the types before it.
pub(super) fn roll_of(w: &SimulationWorld, kind: ItemKindId) -> i64 {
    let class = nethacked_data::objclass_of(kind).class;
    let before = nethacked_data::ObjIdx::all().take_while(|&i| i != kind.obj_index());
    let of_class = before.filter(|&i| w.objects.row(i).class == class);
    of_class.map(|i| i64::from(w.oc_prob_at(i))).sum::<i64>() + 1
}

// C: mklev.c fill_ordinary_room
// C: mkobj.c mksobj_init (a weapon)
#[test]
fn an_object_is_whole_before_the_rooms_next_draw() {
    let mut w = one_square(Tile::Room);
    let arrow = [
        ("rnd", 100, 1),  // a weapon
        ("rnd", 1002, 1), // an arrow
        ("rnd", 2, 1),    // its number
        ("rn2", 6, 0),    // 6 of them
        ("rn2", 11, 0),   // positive
        ("rne", 3, 1),    // +1
        ("rn2", 2, 1),    // blessed
        ("rn2", 100, 0),  // poisoned
        ("rn2", 20, 1),   // no artifact
        ("rn2", 100, 1),  // not proofed
        ("rn2", 80, 1),   // not rusty
        ("rn2", 80, 1),   // nor corroded
        ("rn2", 1000, 1), // nor greased
        ("rn2", 5, 0),    // another object
    ];
    let armor = [
        ("rnd", 100, 11), // an armor
        ("rnd", 1000, 1), // the first
        ("rnd", 2, 2),    // its number
        ("rn2", 10, 1),   // perhaps bad
        ("rn2", 11, 1),   // but no
        ("rn2", 10, 1),   // nor good
        ("rn2", 10, 1),   // nor blessed or cursed
        ("rn2", 40, 1),   // no artifact
        ("rn2", 100, 1),
        ("rn2", 80, 1),
        ("rn2", 80, 1),
        ("rn2", 1000, 1), // not greased
        ("rn2", 5, 1),    // no more
    ];
    let draws = [&arrow[..], &SQUARE, &armor].concat();
    fill(&mut w, BranchId::DungeonsOfDoom, &draws);
    let at = Coord::new_unchecked(SPOT.0, SPOT.1);
    let items = objects(&w);
    assert_eq!(items.len(), 2);
    let on_floor = ItemLocation::Floor(at);
    assert!(items.iter().all(|(_, i)| i.location == on_floor));
    let arrow = &items[0].1;
    assert_eq!(arrow.class, ItemClass::Weapon);
    assert_eq!(
        (arrow.quantity, arrow.enchantment, arrow.buc, arrow.poisoned),
        (6, 1, Buc::Blessed, true)
    );
    assert!(!arrow.obj.dknown && !arrow.obj.known, "no one saw it yet");
}

// C: mkobj.c mkbox_cnts
#[test]
fn a_box_is_full_before_the_rooms_next_draw() {
    let mut w = one_square(Tile::Room);
    let chest = roll_of(&w, ItemKindId::CHEST);
    let draws = [
        ("rnd", 100, 42),
        ("rnd", 1000, chest),
        ("rnd", 2, 1),
        ("rn2", 5, 1),
        ("rn2", 10, 0),
        ("rn2", 100, 0),
        ("rn2", 8, 1),
        ("rnd", 100, 82),
        ("rnd", 1000, 1),
        ("rnd", 2, 1),
        ("rnd", 3, 3),
        ("rnd", 75, 75),
        ("rn2", 5, 1),
    ];
    fill(&mut w, BranchId::DungeonsOfDoom, &draws);
    let items = objects(&w);
    let [(chest, it), (_, gold)] = &items[..] else {
        panic!("a chest and its gold: {items:?}");
    };
    assert!(it.locked && it.trapped && it.trap_known);
    assert_eq!(gold.location, ItemLocation::InContainer(*chest));
    assert_eq!((gold.class, gold.quantity), (ItemClass::Coin, 225));
}

// C: mkobj.c mkbox_cnts (an ice box)
// C: makemon.c rndmonst_adj (the level's alignment, the genocided)
#[test]
fn an_ice_boxs_corpse_is_of_the_level_and_keeps_no_timer() {
    let jackal = MonsterSpeciesId::JACKAL;
    for genocided in [false, true] {
        let mut w = one_square(Tile::Room);
        made::made(&mut w);
        let mut rules = (*w.ruleset).clone();
        for def in &mut rules.monsters {
            // the jackal's chance is 1: C's dungeons keep no alignment of dungeon.lua's
            // (dungeon.c:1092, three bits of a mask four bits up)
            (def.frequency, def.maligntyp) = (u32::from(def.id == Some(jackal)), 0);
            if def.id != Some(jackal) {
                def.gen_flags.push("nogen".into());
            }
        }
        w.ruleset = std::sync::Arc::new(rules);
        let (mut species, mut made) = (vec![("rn2", 1, 0)], "JACKAL");
        if genocided {
            let name = w.ruleset.monster_by_id(jackal).unwrap().name.clone();
            w.genocide_registry.genocided_species.insert(name);
            // genocide sets G_NOCORPSE: 50 tries, then a human's corpse
            // (mkobj.c:900-911)
            let all = MonsterSpeciesId::LONG_WORM_TAIL.index() as i64;
            (species, made) = (vec![("rn2", all, jackal.index() as i64); 50], "HUMAN");
        }
        let ice_box = roll_of(&w, ItemKindId::ICE_BOX);
        let mut draws = vec![
            ("rnd", 100, 42),
            ("rnd", 1000, ice_box),
            ("rnd", 2, 1),
            ("rn2", 21, 1),
            ("rnd", 2, 1),
        ];
        draws.extend(species);
        draws.extend([("rn2", 2, 0), ("rnz", 25, 30), ("rn2", 5, 1)]);
        fill(&mut w, BranchId::GnomishMines, &draws);
        let mut corpses = w.arena.items.values().filter(|i| i.is_corpse());
        let corpse = corpses.next().expect("a corpse in the ice box");
        assert_eq!(
            corpse.corpse_species,
            Some(nethacked_arena::CorpseSpecies::Vanilla(made.into()))
        );
        assert_eq!(corpse.obj.age, 0);
        assert!(w.object_timers.entries().is_empty());
    }
}

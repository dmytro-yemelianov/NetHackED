//! The objects at fixed places have `mksobj`'s random state, as C's level code
//! makes them (`create_object`, `mongets`: both call `mksobj` with `init`).

use super::room_item_tests::{first, one_square, tape};
use super::*;
use nethacked_arena::ItemRecord;
use nethacked_types::{Buc, Coord};

const AT: Coord = Coord::new_unchecked(3, 4);

/// A new level, made on turn 250, and the objects `name` on its floor.
fn made(seed: u64, branch: BranchId, depth: usize, name: &str) -> (SimulationWorld, Vec<ItemId>) {
    let mut w = SimulationWorld::new_with_seed(seed);
    w.scheduler.turn = 250;
    let floor = |i: &ItemRecord| matches!(i.location, ItemLocation::Floor(_));
    w.arena.items.retain(|_, i| !floor(i)); // the first level's
    (w.current_branch, w.depth) = (branch, depth);
    w.unpack_or_generate_level(branch, depth);
    let items = w.arena.items.iter();
    let named = items.filter(|(_, i)| i.name == name && floor(i));
    let ids = named.map(|(id, _)| id).collect();
    (w, ids)
}

// C: `mongets`, makemon.c lines 2187 `mksobj(otyp, TRUE, FALSE)` and 2209
// (neither blessed nor cursed); mkobj.c:1048 `otmp->spe = 3`
#[test]
fn the_bell_of_opening_has_its_three_charges() {
    for seed in 0..8 {
        let (mut w, bells) = made(seed, BranchId::Gehennom, 1, "Bell of Opening");
        assert_eq!(bells.len(), 1);
        w.fully_identify_obj(bells[0]);
        assert_eq!(w.arena.items[bells[0]].buc, Buc::Uncursed);
        assert_eq!(w.doname_observe(bells[0]), "the Bell of Opening (0:3)");
    }
}

// C: sp_lev.c:2212 create_object `mksobj_at(o->id, x, y, TRUE, !named)`;
// mkobj.c:988-995: a candle's `spe` and `age = 20L * oc_cost`
#[test]
fn gehennoms_candles_are_whole_and_one_to_a_spot() {
    let mut blessings = std::collections::BTreeSet::new();
    for seed in 0..8 {
        let (w, candles) = made(seed, BranchId::Gehennom, 5, "wax candle");
        assert_eq!(candles.len(), 7);
        for id in candles {
            let c = &w.arena.items[id];
            let state = (c.enchantment, c.obj.age, c.quantity, c.weight);
            assert_eq!(state, (1, 400, 1, 2), "seed {seed}");
            blessings.insert(w.bcsign(id));
        }
        // C: `mongets`, makemon.c lines 2204 to 2208
        let (w, vlads) = made(seed, BranchId::Gehennom, 5, "Candelabrum of Invocation");
        let c = &w.arena.items[vlads[0]];
        let state = (c.enchantment, c.obj.age, c.obj.lamplit, c.buc);
        assert_eq!(state, (0, 0, false, Buc::Uncursed), "seed {seed}");
    }
    assert_eq!(
        blessings.len(),
        3,
        "the script names no blessing: {blessings:?}"
    );
}

// C: mkobj.c mkbox_cnts; soko1-1.lua:104 `buc="not-cursed"`
#[test]
fn sokobans_bag_may_hold_something_and_is_never_cursed() {
    let mut full = 0;
    for seed in 0..40 {
        let (w, bags) = made(seed, BranchId::Sokoban, 1, "bag of holding");
        assert_eq!(bags.len(), 1);
        full += usize::from(!w.arena.items_in_container(bags[0]).is_empty());
        assert_ne!(w.arena.items[bags[0]].buc, Buc::Cursed);
    }
    assert!((10..40).contains(&full), "{full} of 40 bags hold something");
}

// C: sp_lev.c:2212 (`!named` allows an artifact; no erosion and no grease but
// the script's); `mongets`, makemon.c line 2187 (FALSE: no artifact)
#[test]
fn a_script_may_make_an_artifact_and_mongets_may_not() {
    let sword = [
        ("rnd", 2, 1),
        ("rn2", 11, 1),
        ("rn2", 10, 1),
        ("rn2", 10, 1),
    ];
    let proofed_and_greased = [("rn2", 100, 0), ("rn2", 1000, 0)];
    let place = first(BranchId::DungeonsOfDoom);
    let state = |w: &SimulationWorld, id: Option<ItemId>| {
        let item = &w.arena.items[id.expect("in vanilla")];
        assert_eq!(item.location, ItemLocation::Floor(AT));
        (item.proofed, item.obj.greased)
    };

    let mut w = one_square(Tile::Room);
    let draws = [&sword[..], &[("rn2", 20, 1)], &proofed_and_greased].concat();
    w.attach_tape(tape(&draws));
    let id = w.place_maker_object(ItemKindId::LONG_SWORD, AT, Script::default(), place);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(state(&w, id), (false, false));

    let mut w = one_square(Tile::Room);
    w.attach_tape(tape(&[&sword[..], &proofed_and_greased].concat()));
    let id = w.mongets_on_floor(ItemKindId::LONG_SWORD, AT, place);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(state(&w, id), (true, true));
}

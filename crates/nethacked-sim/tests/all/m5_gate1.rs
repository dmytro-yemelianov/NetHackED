//! M5a gate 1 (F1): what the lanes of wave 1 say together. The replays run
//! over whole traces; the other tests join two lanes each: a monster made
//! with a pack wears and wields it (`create`, `gear`), a mimic is drawn as its
//! disguise (`create`, `sight`), a monster picks up through `can_carry`
//! (`walk`, `gear`), armor lowers the hero's chance to hit (`gear`, the hero's
//! blows).

use std::collections::BTreeSet;

use nethacked_arena::{ItemId, ItemLocation, MApType};
use nethacked_data::symbols::cmap::{S_hcdoor, S_ndoor, S_tree, S_vcdoor};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId, ObjIdx, WornMask};
use nethacked_sim::mgear::NEED_HTH_WEAPON;
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::oracle::{self, replay_calls, stub_call};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, ItemClass};
use rand::SeedableRng;

#[path = "support/gear.rs"]
mod gear;
#[path = "support/pack.rs"]
mod pack;
#[path = "support/pack_hero.rs"]
mod pack_hero;
use gear::{give_worn, monster};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

// ---- the traces, whole ----

/// The functions that a trace of `tests/oracle/traces` records calls of and
/// that `stub_call` can replay.
const REPLAYED: [&str; 12] = [
    "mfndpos",
    "set_apparxy",
    "m_move",
    "postmov",
    "dog_move",
    "m_dowear",
    "mon_wield_item",
    "mpickstuff",
    "onscary",
    "makemon",
    "newcham",
    "mon_arrive",
];

/// Every call of every function of `REPLAYED` that `trace` records: each
/// agrees, or enters a stub that a card
/// of wave 2 fills.
fn whole(trace: &str) -> usize {
    let text = std::fs::read_to_string(format!(
        "{}/../../tests/oracle/traces/{trace}.trace",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("a trace");
    let t = oracle::load(trace);
    let mut replayed = 0;
    for function in REPLAYED {
        if !text.contains(&format!("call {function} ")) {
            continue;
        }
        let r = replay_calls(&t, function, stub_call(function));
        println!("{trace}: {}", r.summary());
        assert!(r.differed.is_empty(), "{trace} {function}: {}", r.summary());
        replayed += r.calls;
    }
    replayed
}

// C: monmove.c m_move, mon.c mpickstuff, worn.c m_dowear, weapon.c mon_wield_item
#[test]
fn items_pickup_replays_whole() {
    assert!(whole("items-pickup") > 0);
}

// `makemon-all` and `makemon-random` replay in `makemon_tests`
// (`every_species_is_made_as_c_makes_it`, `a_random_monster_comes_as_c_makes_it`):
// since gate 1 only the calls that enter D2, a priest's god and a worm's tail
// are excused there. Here they would take four minutes.

// ---- a pack is worn and wielded ----

const THERE: Coord = Coord::new_unchecked(40, 10);

fn index(w: &SimulationWorld, species: MonsterSpeciesId) -> usize {
    let mut all = w.ruleset.monsters.iter();
    all.position(|d| d.id == Some(species)).unwrap()
}

// C: makemon.c makemon (m_initinv, m_dowear), weapon.c mon_wield_item
#[test]
fn a_monster_made_with_a_pack_wears_and_wields_it() {
    let (mut dressed, mut armed) = (0, 0);
    for seed in 0..40 {
        let mut w = pack::hero();
        w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        let m = index(&w, MonsterSpeciesId::SOLDIER);
        let soldier = w
            .makemon(Some(m), Some(THERE), MmFlags::NOGRP, &mut Vec::new())
            .expect("a soldier");
        let pack = w.minvent(soldier);
        // what the soldier wears is the armor of its pack that C marked
        let worn = w.arena.actors[soldier].mon.misc_worn_check;
        let suits: Vec<ItemId> = pack
            .iter()
            .copied()
            .filter(|id| w.arena.items[*id].obj.owornmask & worn != 0)
            .collect();
        for id in &suits {
            assert_eq!(w.arena.items[*id].class, ItemClass::Armor);
        }
        dressed += usize::from(!suits.is_empty());
        // it takes its weapon in hand at its next move
        let weapon = pack
            .iter()
            .any(|id| w.arena.items[*id].class == ItemClass::Weapon);
        if weapon {
            w.arena.actors[soldier].mon.weapon_check = NEED_HTH_WEAPON;
            assert!(w.mon_wield_item(soldier, &mut Vec::new()));
            let mw = w.arena.actors[soldier].mon.mw.expect("it wields");
            assert!(w.arena.items[mw].obj.owornmask & WornMask::W_WEP.bits() != 0);
            armed += 1;
        }
    }
    assert!(dressed > 0 && armed > 0, "{dressed} dressed, {armed} armed");
}

// ---- a mimic is drawn as its disguise ----

fn lightblocker(kind: MApType, look: u32) -> bool {
    match kind {
        MApType::Object => look == u32::from(K::BOULDER.obj_index().c_otyp()),
        MApType::Furniture => {
            let look = look as usize;
            look < S_ndoor || [S_hcdoor, S_vcdoor, S_tree].contains(&look)
        }
        MApType::Nothing | MApType::Monster => false,
    }
}

// C: makemon.c set_mimic_sym, monst.h is_lightblocker_mappear
#[test]
fn a_mimic_made_by_makemon_blocks_the_view_as_its_disguise_does() {
    let mut objects = BTreeSet::new();
    for seed in 0..60 {
        let mut w = pack::hero();
        w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        let m = index(&w, MonsterSpeciesId::GIANT_MIMIC);
        let mimic = w
            .makemon(Some(m), Some(THERE), MmFlags::NONE, &mut Vec::new())
            .expect("a giant mimic");
        let at = w.arena.actors[mimic].coord;
        let mon = &w.arena.actors[mimic].mon;
        let (kind, look) = (mon.m_ap_type, mon.mappearance);
        // an object's look is C's number, which the loader and sight read
        if kind == MApType::Object {
            let idx = u16::try_from(look).ok().and_then(ObjIdx::from_c_otyp);
            assert!(idx.is_some(), "seed {seed}: {look} is no object of C");
            objects.insert(look);
        }
        assert_eq!(w.does_block(at), lightblocker(kind, look), "seed {seed}");
    }
    assert!(!objects.is_empty(), "some mimic poses as an object");
}

// ---- can_carry ----

fn lay(w: &mut SimulationWorld, at: Coord, kind: K) -> ItemId {
    w.makeknown(kind);
    pack_hero::new_object(w, kind, ItemLocation::Floor(at), Buc::Uncursed, 0)
}

// C: mon.c can_carry, mpickstuff
#[test]
fn a_monster_picks_up_what_it_can_carry_and_leaves_the_rest() {
    let mut w = pack_hero::hero();
    let orc = monster(&mut w, "hill orc", 11);
    let at = w.arena.actors[orc].coord;
    let mut taken = 0;
    for _ in 0..12 {
        let sword = lay(&mut w, at, K::PLATE_MAIL);
        let can = w.can_carry(orc, sword);
        let took = w.mpickstuff(orc, &mut Vec::new());
        assert_eq!(took, can > 0, "it takes what it can carry");
        if !took {
            break;
        }
        taken += 1;
    }
    assert!((1..12).contains(&taken), "the load stops it: {taken}");
    assert!(!w.arena.items_at_floor(at).is_empty());
}

// ---- find_mac ----

/// A bare-handed blow of the hero at a straw golem that wears `armor`, the
/// generator seeded to `seed`: whether it hit.
fn blow(armor: &[(K, WornMask)], seed: u64) -> bool {
    let mut w = pack_hero::hero();
    let golem = monster(&mut w, "straw golem", 11);
    for (kind, mask) in armor {
        give_worn(&mut w, golem, *kind, Buc::Uncursed, 0, *mask);
    }
    w.rng = SeedableRng::seed_from_u64(seed);
    let east = Coord::new_unchecked(11, 5);
    let events = w.step_player_action(ActionAst::MeleeAttack(east));
    events
        .iter()
        .any(|e| matches!(e, GameEvent::AttackLanded { target, .. } if *target == golem))
}

// C: worn.c find_mac, uhitm.c find_roll_to_hit
#[test]
fn armor_lowers_the_hero_chance_to_hit() {
    let armor = [
        (K::DWARVISH_IRON_HELM, WornMask::W_ARMH),
        (K::ELVEN_MITHRIL_COAT, WornMask::W_ARM),
    ];
    let (mut bare, mut armored) = (0, 0);
    for seed in 0..200 {
        let (a, b) = (blow(&[], seed), blow(&armor, seed));
        assert!(a || !b, "seed {seed}: what hits armor hits bare skin");
        bare += usize::from(a);
        armored += usize::from(b);
    }
    assert!(armored < bare, "{armored} hits against armor, {bare} bare");
}

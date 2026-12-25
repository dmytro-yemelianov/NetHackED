//! The starting kits as C gives them (C `u_init.c`): through world creation,
//! and replayed from the kit's `startup-*` traces.

#[path = "support/objects.rs"]
mod objects;

use nethacked_arena::{ItemLocation, ItemRecord};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::u_init::ELF_INSTRUMENTS;
use nethacked_data::{
    race_kit_substitute, role_kits, CharacterConfig, ItemKindId as K, RaceId, RoleId,
};
use nethacked_sim::oracle::{self, Draw, Trace, TraceEvent};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Buc, ItemClass};

const SEEDS: std::ops::Range<u64> = 1..13;

fn hero(seed: u64, role: RoleId, race: RaceId) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        race,
        ..CharacterConfig::default()
    };
    SimulationWorld::new_with_character(seed, config)
}

fn pack(w: &SimulationWorld) -> Vec<(nethacked_arena::ItemId, &ItemRecord)> {
    let ids = w.arena.items_carried_by(w.player_id);
    ids.into_iter().map(|id| (id, &w.arena.items[id])).collect()
}

fn name(w: &SimulationWorld, kind: K) -> String {
    w.ruleset
        .item_by_id(kind)
        .expect("vanilla kind")
        .name
        .clone()
}

/// The carried item of `kind`, if any.
fn find(w: &SimulationWorld, kind: K) -> Option<(nethacked_arena::ItemId, &ItemRecord)> {
    let want = name(w, kind);
    pack(w).into_iter().find(|(_, it)| it.name == want)
}

/// Units carried of `class`.
fn count(w: &SimulationWorld, class: ItemClass) -> u32 {
    let of_class = pack(w).into_iter().filter(|(_, it)| it.class == class);
    of_class.map(|(_, it)| it.quantity).sum()
}

// C: allmain.c moveloop_preamble (reset_justpicked)
#[test]
fn a_new_games_kit_was_not_just_picked_up() {
    for role in [RoleId::Valkyrie, RoleId::Healer, RoleId::Archaeologist] {
        let mut w = hero(3, role, RaceId::Human);
        let marked = |w: &SimulationWorld| -> Vec<String> {
            let marked = pack(w).into_iter().filter(|(_, it)| it.obj.pickup_prev);
            marked.map(|(_, it)| it.name.clone()).collect()
        };
        assert!(pack(&w).len() > 3, "{role:?} has a kit");
        assert_eq!(marked(&w), [""; 0], "{role:?}");
        // what she picks up is marked, alone
        let floor = ItemLocation::Floor(w.hero_coord());
        let rec = w
            .ruleset
            .create_item_record_by_id(K::BUGLE, floor.clone(), Buc::Uncursed);
        w.arena.items.retain(|_, it| it.location != floor);
        w.arena.spawn_item(rec.unwrap());
        w.step_player_action(ActionAst::PickUp);
        assert_eq!(marked(&w), ["bugle"], "{role:?}");
    }
}

// C: u_init.c ini_inv_adjust_obj (trspe, no cursed kit)
// C: u_init.c ini_inv_use_obj (her spear wielded, her shield worn)
#[test]
fn valkyrie_kit_is_cs() {
    for seed in SEEDS {
        let w = hero(seed, RoleId::Valkyrie, RaceId::Human);
        let (spear, it) = find(&w, K::SPEAR).expect("spear");
        assert_eq!((it.enchantment, it.quantity), (1, 1));
        let (_, it) = find(&w, K::DAGGER).expect("dagger");
        assert_eq!((it.enchantment, it.quantity), (0, 1));
        let (shield, it) = find(&w, K::SMALL_SHIELD).expect("small shield");
        assert_eq!(it.enchantment, 3);
        let (_, it) = find(&w, K::FOOD_RATION).expect("food ration");
        // C mksobj_init: one time in six a food comes in two
        assert!((1..=2).contains(&it.quantity), "{}", it.quantity);
        assert_eq!(it.buc, Buc::Uncursed);
        // C's 1-in-6 Lamp is the only other thing she may carry.
        let lamp = name(&w, K::OIL_LAMP);
        assert_eq!(pack(&w).iter().filter(|(_, i)| i.name != lamp).count(), 4);
        assert!(pack(&w).iter().all(|(_, i)| i.buc != Buc::Cursed));
        assert_eq!(w.player_gold, 0);
        assert_eq!(w.uwep(), Some(spear));
        assert_eq!(w.worn_in(ArmorSlot::Shield), Some(shield));
    }
}

// C: u_init.c ini_inv_adjust_obj (the marker's trspe + rn2(4))
// C: u_init.c ini_inv_mkobj_filter (one of each class-only entry)
#[test]
fn wizard_kit_fixed_items_are_cs() {
    for seed in SEEDS {
        let w = hero(seed, RoleId::Wizard, RaceId::Human);
        let (staff, it) = find(&w, K::QUARTERSTAFF).expect("quarterstaff");
        assert_eq!((it.enchantment, it.buc), (1, Buc::Blessed));
        assert_eq!(w.uwep(), Some(staff));
        let (cloak, it) = find(&w, K::CLOAK_OF_MAGIC_RESISTANCE).expect("cloak");
        assert_eq!(it.enchantment, 0);
        assert_eq!(w.worn_in(ArmorSlot::Cloak), Some(cloak));
        let (_, it) = find(&w, K::SPE_FORCE_BOLT).expect("spellbook of force bolt");
        assert_eq!(it.buc, Buc::Blessed);
        assert!(w
            .spells
            .spl_book
            .iter()
            .any(|s| s.sp_id == K::SPE_FORCE_BOLT));
        assert_eq!(count(&w, ItemClass::Wand), 1);
        assert_eq!(count(&w, ItemClass::Ring), 2);
        assert_eq!(count(&w, ItemClass::Potion), 3);
        assert_eq!(count(&w, ItemClass::Scroll), 3);
        assert_eq!(count(&w, ItemClass::Spellbook), 2);
        let (_, it) = find(&w, K::MAGIC_MARKER).expect("magic marker");
        assert!(
            (19..=22).contains(&it.enchantment),
            "marker {}",
            it.enchantment
        );
    }
}

// C: u_init.c ini_inv_obj_substitution (the orcish weapons)
// C: u_init.c trquan (6 to 15 daggers)
// C: u_init.c u_init_race (an orc's two extra foods)
#[test]
fn orcish_rogue_kit() {
    for seed in SEEDS {
        let w = hero(seed, RoleId::Rogue, RaceId::Orc);
        let (sword, _) = find(&w, K::ORCISH_SHORT_SWORD).expect("orcish short sword");
        let (_, daggers) = find(&w, K::ORCISH_DAGGER).expect("orcish daggers");
        assert!((6..=15).contains(&daggers.quantity), "{}", daggers.quantity);
        assert_eq!((daggers.buc, daggers.enchantment), (Buc::Uncursed, 0));
        assert!(find(&w, K::SHORT_SWORD).is_none() && find(&w, K::DAGGER).is_none());
        assert_eq!(
            find(&w, K::LEATHER_ARMOR).map(|(_, a)| a.enchantment),
            Some(1)
        );
        for kind in [K::POT_SICKNESS, K::LOCK_PICK, K::SACK] {
            assert!(find(&w, kind).is_some(), "{}", name(&w, kind));
        }
        assert_eq!(w.uwep(), Some(sword));
        assert_eq!(w.player_gold, 0);
        // The Rogue's kit has no food: all of it is the orc's Xtra_food.
        assert!(count(&w, ItemClass::Food) >= 2);
    }
}

// C: u_init.c u_init_role (every role's fixed entries)
// C: u_init.c u_init_race (an elven wizard's instrument)
#[test]
fn kit_fixed_entries_every_role() {
    let races = [
        RaceId::Human,
        RaceId::Elf,
        RaceId::Dwarf,
        RaceId::Gnome,
        RaceId::Orc,
    ];
    for role in [
        RoleId::Archaeologist,
        RoleId::Barbarian,
        RoleId::Healer,
        RoleId::Knight,
        RoleId::Monk,
        RoleId::Rogue,
        RoleId::Tourist,
        RoleId::Valkyrie,
        RoleId::Wizard,
    ] {
        for race in races {
            let w = hero(7, role, race);
            // A Barbarian gets one of her two kits (C: rn2(100) >= 50).
            let carries_kit = role_kits(role).iter().any(|kit| {
                kit.iter().filter_map(|e| e.trotyp).all(|kind| {
                    let kind = race_kit_substitute(race, kind).unwrap_or(kind);
                    find(&w, kind).is_some()
                })
            });
            assert!(carries_kit, "{role:?} {race:?}: {:?}", pack(&w));
            if (role, race) == (RoleId::Wizard, RaceId::Elf) {
                let flute = ELF_INSTRUMENTS.iter().any(|&k| find(&w, k).is_some());
                assert!(flute, "an elven wizard's instrument");
            }
            assert!(pack(&w).iter().all(|(_, i)| i.buc != Buc::Cursed));
        }
    }
}

// C: u_init.c u_init_role (Healer rn1(1000, 1001), Tourist rnd(1000))
#[test]
fn starting_gold_is_cs() {
    for seed in SEEDS {
        let gold = |role| {
            let w = hero(seed, role, RaceId::Human);
            assert_eq!(w.ending.umoney0, w.player_gold);
            w.player_gold
        };
        assert_eq!(gold(RoleId::Valkyrie), 0);
        assert!((1001..=2000).contains(&gold(RoleId::Healer)));
        assert!((1..=1000).contains(&gold(RoleId::Tourist)));
    }
}

/// The draws of C's `u_init_inventory_attrs`, and the number its first
/// object gets.
fn kit_step(t: &Trace) -> (Vec<Draw>, u32) {
    let mut kit = None;
    for event in &t.events {
        match (event, &mut kit) {
            (TraceEvent::Step { name, ident }, None) if name == "u_init_inventory_attrs" => {
                kit = Some((Vec::new(), *ident as u32));
            }
            (TraceEvent::Step { .. }, Some(_)) => break,
            (TraceEvent::Rng(d), Some((draws, _))) => draws.push(d.clone()),
            _ => {}
        }
    }
    kit.expect("the trace marks the kit's step")
}

/// The hero of the trace with the kit made again from C's draws, and C's
/// draws the engine does not take.
fn replay_kit(name: &str, role: RoleId) -> (SimulationWorld, Trace, Vec<Draw>) {
    let t = oracle::load(name);
    let mut w = hero(1, role, RaceId::Human);
    let (draws, ident) = kit_step(&t);
    w.ident = ident;
    w.attach_tape(draws.clone());
    w.u_init_inventory_attrs();
    let left = draws[draws.len() - w.tape_left()..].to_vec();
    (w, t, left)
}

/// The pack against the trace's `pack` lines, in C's order of letters.
fn check_pack(w: &SimulationWorld, t: &Trace) {
    let probes = oracle::probes(t);
    let lines = probes.iter().filter(|p| p.starts_with("pack "));
    let lines: Vec<&String> = lines.collect();
    let carried = pack(w);
    assert_eq!(carried.len(), lines.len(), "{carried:?}");
    for ((id, item), line) in carried.into_iter().zip(lines) {
        objects::check(w, id, line);
        let o = &item.obj;
        for (key, bit) in [
            ("bknown", o.bknown),
            ("rknown", o.rknown),
            ("cknown", o.cknown),
            ("lknown", o.lknown),
        ] {
            assert_eq!(i64::from(bit), objects::num(line, key), "{key} of {line}");
        }
        let worn = objects::num(line, "owornmask");
        assert_eq!(i64::from(w.owornmask(id).bits()), worn, "{line}");
    }
}

const STARTUPS: [(&str, RoleId); 5] = [
    ("startup-valkyrie-01", RoleId::Valkyrie),
    ("startup-valkyrie-02", RoleId::Valkyrie),
    ("startup-wizard-01", RoleId::Wizard),
    ("startup-wizard-02", RoleId::Wizard),
    ("startup-wizard-03", RoleId::Wizard),
];

// C: u_init.c u_init_inventory_attrs
// C: u_init.c ini_inv (the kit's numbers start where the level's end: F26)
#[test]
fn the_kit_is_made_as_c_makes_it() {
    for (name, role) in STARTUPS {
        let (w, t, left) = replay_kit(name, role);
        check_pack(&w, &t);
        // What is left is C's vary_init_attr, which the engine has not: six
        // draws, and one more for each attribute that varies.
        let vary = |d: &&Draw| d.site.starts_with("vary_init_attr ");
        assert_eq!(left.iter().filter(vary).count(), left.len(), "{left:?}");
        let varied = left.iter().filter(|d| d.args == [7]).count();
        assert_eq!(left.len(), 6 + varied, "{name}");
        if varied == 0 {
            let attrs: Vec<i32> = (0..6).map(|i| w.hero_attr(i)).collect();
            let mut c = hero(1, role, RaceId::Human);
            oracle::hero_from_header(&mut c, &t);
            let c: Vec<i32> = (0..6).map(|i| c.hero_attr(i)).collect();
            assert_eq!(attrs, c, "{name}");
        }
        let steps = oracle::steps(&t);
        let after = steps.iter().find(|s| s.0 == "u_init_skills_discoveries");
        assert_eq!(u64::from(w.ident), after.expect("the next step").1);
    }
}

// C: mkobj.c mksobj_init (food: !rn2(6) makes two)
// C: u_init.c ini_inv (F25)
#[test]
fn valkyrie_with_two_food_rations() {
    let (w, _, _) = replay_kit("startup-valkyrie-02", RoleId::Valkyrie);
    let (_, food) = find(&w, K::FOOD_RATION).expect("food ration");
    assert_eq!((food.quantity, food.weight), (2, 40));
    let (w, _, _) = replay_kit("startup-valkyrie-01", RoleId::Valkyrie);
    let (_, food) = find(&w, K::FOOD_RATION).expect("food ration");
    assert_eq!((food.quantity, food.weight), (1, 20));
}

// C: mklev.c fill_ordinary_room (mkobj_at(RANDOM_CLASS, x, y, TRUE))
#[test]
fn room_loot_goes_through_mkobj() {
    let (mut made, mut boxes) = (0, 0);
    for seed in 0..60 {
        let mut w = SimulationWorld::new_with_seed(seed);
        for _ in 0..4 {
            let before = w.ident;
            let hero = &mut w.arena.actors[w.player_id];
            (hero.hp, hero.coord) = (5000, w.level.stairs_down);
            w.step_player_action(ActionAst::Descend);
            for (id, item) in w.arena.items.iter() {
                if !matches!(item.location, ItemLocation::Floor(_)) {
                    continue;
                }
                // a number of its own, and no one has seen it
                let o = &item.obj;
                assert!((before..w.ident).contains(&o.o_id), "{item:?}");
                assert!(!o.bknown && !o.rknown && !o.lknown, "{item:?}");
                made += 1;
                for inside in objects::contents(&w, id) {
                    // the box is numbered before what is in it, but the gold of a throne
                    // room's coffers before the chest (mkroom.c fill_zoo), and the way of escape
                    // from the water-surrounded vault (themerms.lua)
                    let inside = &w.arena.items[inside];
                    let coffers = (item.enchantment == 2 && inside.name == "gold piece")
                        || (1..=2).contains(&o.o_id.wrapping_sub(inside.obj.o_id)); // next_ident's rnd(2)
                    assert!(
                        coffers || inside.obj.o_id > o.o_id,
                        "{seed} {item:?} {inside:?}"
                    );
                    boxes += 1;
                }
            }
            let numbers = w.arena.items.values().map(|i| i.obj.o_id);
            let mut numbers: Vec<u32> = numbers.filter(|&n| n >= before).collect();
            let count = numbers.len();
            numbers.sort_unstable();
            numbers.dedup();
            assert_eq!(numbers.len(), count, "no number twice");
        }
    }
    assert!(made > 200 && boxes > 0, "{made} objects, {boxes} in boxes");
}

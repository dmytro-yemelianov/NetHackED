//! The starting kits as C gives them (C `u_init.c`), through world creation.

use nethacked_arena::ItemRecord;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::u_init::ELF_INSTRUMENTS;
use nethacked_data::{
    race_kit_substitute, role_kits, CharacterConfig, ItemKindId as K, RaceId, RoleId,
};
use nethacked_sim::{SimulationWorld, SpellKind};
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
        assert_eq!((it.quantity, it.buc), (1, Buc::Uncursed));
        // C's 1-in-6 Lamp is the only other thing she may carry.
        let lamp = name(&w, K::OIL_LAMP);
        assert_eq!(pack(&w).iter().filter(|(_, i)| i.name != lamp).count(), 4);
        assert!(pack(&w).iter().all(|(_, i)| i.buc != Buc::Cursed));
        assert_eq!(w.player_gold, 0);
        assert_eq!(w.uwep(), Some(spear));
        assert_eq!(w.equipment.worn(ArmorSlot::Shield), Some(shield));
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
        assert_eq!(w.equipment.worn(ArmorSlot::Cloak), Some(cloak));
        let (_, it) = find(&w, K::SPE_FORCE_BOLT).expect("spellbook of force bolt");
        assert_eq!(it.buc, Buc::Blessed);
        assert!(w
            .known_spells
            .iter()
            .any(|(s, _)| *s == SpellKind::ForceBolt));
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

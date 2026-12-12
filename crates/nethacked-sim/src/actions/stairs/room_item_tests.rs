use super::*;
use nethacked_data::generation::ObjectTable;
use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

use nethacked_data::ITEM_CATALOG as catalog; // static-ok: independent test oracle

#[test]
fn rejected_room_object_initializes_before_continuation_draw() {
    let rules = nethacked_data::Ruleset::vanilla();
    // Independent C class total; selecting zero gives the first kind, arrow.
    let total: u32 = catalog
        .iter() // static-ok: test oracle
        .filter(|a| a.class == nethacked_types::ItemClass::Weapon && !a.artifact)
        .map(|a| a.prob)
        .sum();
    let trace = [
        (100, 0),   // mkobj class: weapon
        (total, 0), // kind: arrow
        (6, 0),     // multigen quantity: 6
        (11, 0),    // positive enchantment branch
        (3, 1),     // rne(3): +1
        (2, 1),     // blessed
        (100, 0),   // poisoned
        (5, 1),     // room continuation: stop
    ];
    for passable in [false, true] {
        let level = nethacked_dungeon::DungeonLevel::new_solid(if passable {
            Tile::Room
        } else {
            Tile::Stone
        });
        let coord = Coord::new(3, 4).unwrap();
        assert_eq!(level.is_passable(coord), passable);
        let mut rng = ChaCha8Rng::seed_from_u64(918);
        let mut expected_rng = rng.clone();
        // This state oracle is independent of both the helper and replay:
        // one consumed word for each of the eight prescribed C draws.
        for _ in 0..8 {
            expected_rng.next_u64();
        }
        let mut draws = trace.iter();
        let (item, keep_generating) = roll_room_object(
            &rules,
            &level,
            Some(coord),
            ObjectTable::Dungeon,
            nethacked_data::containers::ContainerContext {
                hero_level: 1,
                level_difficulty: 1,
                moves: 1,
                in_mklev: true,
            },
            None,
            |n| {
                let &(bound, value) = draws.next().expect("unexpected draw");
                assert_eq!(
                    n, bound,
                    "initializer must precede continuation, including rejected placement"
                );
                rng.next_u64();
                value
            },
        );
        assert_eq!(draws.len(), 0);
        assert_eq!(rng.next_u64(), expected_rng.next_u64());
        assert!(!keep_generating);
        if passable {
            let item = item.unwrap().item;
            assert_eq!(item.name, rules.item_by_id(ItemKindId::ARROW).unwrap().name);
            assert_eq!(item.location, ItemLocation::Floor(coord));
            assert_eq!(
                (item.quantity, item.enchantment, item.buc, item.poisoned),
                (6, 1, Buc::Blessed, true)
            );
        } else {
            assert!(
                item.is_none(),
                "walled room rejects the fully initialized object"
            );
        }
    }
}
#[test]
fn rejected_room_container_finishes_contents_before_continuation() {
    let rules = nethacked_data::Ruleset::vanilla();
    let tool_total: u32 = catalog
        .iter()
        .filter(|a| a.class == nethacked_types::ItemClass::Tool && !a.artifact)
        .map(|a| a.prob)
        .sum(); // static-ok: test oracle
    let chest_roll: u32 = catalog
        .iter()
        .filter(|a| {
            a.class == nethacked_types::ItemClass::Tool && !a.artifact && a.id < ItemKindId::CHEST
        })
        .map(|a| a.prob)
        .sum(); // static-ok: test oracle
    let trace = [
        (100, 41),
        (tool_total, chest_roll),
        (5, 1),
        (10, 0),
        (100, 0),
        (8, 1),
        (100, 81),
        (1000, 0),
        (3, 2),
        (75, 74),
        (5, 1),
    ];
    for passable in [false, true] {
        let level = nethacked_dungeon::DungeonLevel::new_solid(if passable {
            Tile::Room
        } else {
            Tile::Stone
        });
        let mut draws = trace.iter();
        let (tree, keep) = roll_room_object(
            &rules,
            &level,
            Coord::new(3, 4),
            ObjectTable::Dungeon,
            nethacked_data::containers::ContainerContext {
                hero_level: 1,
                level_difficulty: 1,
                moves: 1,
                in_mklev: true,
            },
            None,
            |n| {
                let &(bound, value) = draws.next().expect("unexpected room-container draw");
                assert_eq!(n, bound);
                value
            },
        );
        assert_eq!(draws.len(), 0);
        assert!(!keep);
        assert_eq!(tree.is_some(), passable);
        if let Some(tree) = tree {
            assert!(tree.item.locked && tree.item.trapped && tree.item.trap_known);
            assert_eq!(tree.contents[0].item.quantity, 225);
        }
    }
}
#[test]
fn ice_box_room_uses_actual_species_context_registry_and_draws_before_continuation() {
    let mut rules = (*nethacked_data::Ruleset::vanilla()).clone();
    for def in &mut rules.monsters {
        def.frequency = u32::from(def.id == Some(MonsterSpeciesId::JACKAL));
        def.maligntyp = 0;
    }
    let jackal = rules
        .monster_by_id(MonsterSpeciesId::JACKAL)
        .unwrap()
        .name
        .clone();
    let tool_total: u32 = catalog
        .iter()
        .filter(|a| a.class == nethacked_types::ItemClass::Tool && !a.artifact)
        .map(|a| a.prob)
        .sum(); // static-ok: independent test oracle
    let ice_roll: u32 = catalog
        .iter()
        .filter(|a| {
            a.class == nethacked_types::ItemClass::Tool && !a.artifact && a.id < ItemKindId::ICE_BOX
        })
        .map(|a| a.prob)
        .sum(); // static-ok: independent test oracle
                // Lawful alignment adds weight 2 to frequency 1, unlike convenience context.
    let context = nethacked_data::generation::MonsterGenContext {
        hero_level: 1,
        level_difficulty: 1,
        in_hell: false,
        align: nethacked_data::generation::DungeonAlign::Lawful,
        temperature: 0,
    };
    // Eliminate alignment bonuses on the other definitions: uncommon flag.
    for def in &mut rules.monsters {
        if def.id != Some(MonsterSpeciesId::JACKAL) {
            def.gen_flags.push("nogen".into());
        }
    }
    for genocided in [false, true] {
        let mut registry = nethacked_types::GenocideRegistry::default();
        if genocided {
            registry.genocided_species.insert(jackal.clone());
        }
        let selection = if genocided {
            (
                MonsterSpeciesId::LONG_WORM_TAIL.index() as u32,
                MonsterSpeciesId::JACKAL.index() as u32,
            )
        } else {
            (3, 0)
        };
        let trace = [
            (100, 41),
            (tool_total, ice_roll),
            (21, 1),
            selection,
            (2, 0), // C mksobj corpse gender, before timeout sampling.
            // mkobj.c start_corpse_timeout's rnz(25), before ice cancellation.
            (1000, 0),
            (4, 1),
            (2, 1),
            (5, 1),
        ];
        for passable in [false, true] {
            let level = nethacked_dungeon::DungeonLevel::new_solid(if passable {
                Tile::Room
            } else {
                Tile::Stone
            });
            let mut rng = ChaCha8Rng::seed_from_u64(811);
            let mut expected_rng = rng.clone();
            for _ in &trace {
                expected_rng.next_u64();
            }
            let mut draws = trace.iter();
            let (tree, keep) = roll_room_object(
                &rules,
                &level,
                Coord::new(3, 4),
                ObjectTable::Dungeon,
                nethacked_data::containers::ContainerContext {
                    hero_level: 1,
                    level_difficulty: 1,
                    moves: 1,
                    in_mklev: true,
                },
                Some((&context, &registry)),
                |n| {
                    let &(bound, value) = draws.next().expect("unexpected ice-box room draw");
                    assert_eq!(n, bound);
                    rng.next_u64();
                    value
                },
            );
            assert_eq!(draws.len(), 0);
            assert_eq!(rng.next_u64(), expected_rng.next_u64());
            assert!(!keep);
            assert_eq!(tree.is_some(), passable);
            if let Some(tree) = tree {
                assert!(tree.item.is_ice_box);
                assert_eq!(tree.contents.len(), 1);
                assert_eq!(
                    tree.contents[0].item.corpse_species,
                    Some(nethacked_arena::CorpseSpecies::Vanilla("JACKAL".into()))
                );
                assert_eq!(tree.contents[0].item.corpse_age, 0);
            }
        }
    }
}

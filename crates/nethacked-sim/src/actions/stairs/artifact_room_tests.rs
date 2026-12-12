use super::*;
use nethacked_data::generation::ObjectTable;
use std::collections::BTreeSet;

#[test]
fn accepted_and_rejected_rooms_consume_artifact_draw_before_continuation() {
    let rules = nethacked_data::Ruleset::vanilla();
    let weapons: Vec<_> = rules
        .items
        .iter()
        .filter(|a| a.class == nethacked_types::ItemClass::Weapon && a.generation_weight > 0)
        .collect();
    let total: u32 = weapons.iter().map(|a| a.generation_weight).sum();
    let offset: u32 = weapons
        .iter()
        .take_while(|a| a.id != Some(ItemKindId::LONG_SWORD))
        .map(|a| a.generation_weight)
        .sum();
    for passable in [true, false] {
        let level = nethacked_dungeon::DungeonLevel::new_solid(if passable {
            Tile::Room
        } else {
            Tile::Stone
        });
        let mut history = BTreeSet::new();
        let mut trace = [
            (100, 0),
            (total, offset),
            (11, 1),
            (10, 1),
            (10, 1),
            (20, 0),
            (5, 1),
            (5, 1),
        ]
        .into_iter();
        let (tree, keep) = roll_room_object_with_artifacts(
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
            Some(("Wizard", &mut history)),
            |n| {
                let (bound, roll) = trace.next().expect("unexpected draw");
                assert_eq!(n, bound);
                roll
            },
        );
        assert!(trace.next().is_none());
        assert!(!keep);
        assert_eq!(history, BTreeSet::from(["ART_FIRE_BRAND".to_owned()]));
        assert_eq!(tree.is_some(), passable);
        if let Some(tree) = tree {
            assert_eq!(tree.item.artifact_id.as_deref(), Some("ART_FIRE_BRAND"));
        }
    }
}

#[test]
fn poison_draw_precedes_artifact_chance_even_without_candidates() {
    let rules = nethacked_data::Ruleset::vanilla();
    let total: u32 = rules
        .items
        .iter()
        .filter(|a| a.class == nethacked_types::ItemClass::Weapon && a.generation_weight > 0)
        .map(|a| a.generation_weight)
        .sum();
    let mut trace = [
        (100, 0),
        (total, 0),
        (6, 0),
        (11, 0),
        (3, 1),
        (2, 1),
        (100, 0),
        (20, 0),
        (5, 1),
    ]
    .into_iter();
    let mut history = BTreeSet::new();
    let level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    let (tree, _) = roll_room_object_with_artifacts(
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
        Some(("Wizard", &mut history)),
        |n| {
            let (bound, roll) = trace.next().expect("extra draw");
            assert_eq!(n, bound);
            roll
        },
    );
    assert!(trace.next().is_none());
    assert!(history.is_empty());
    let item = tree.unwrap().item;
    assert!(item.poisoned);
    assert_eq!(item.quantity, 6);
    assert!(item.artifact_id.is_none());
}

//! What a new world starts with, moved out of `world.rs`.

use nethacked_arena::{ActorRecord, EntityArena, ItemLocation};
use nethacked_data::ruleset::Ruleset;
use nethacked_data::ItemKindId;
use nethacked_dungeon::DungeonLevel;
use nethacked_types::{Buc, Coord};

/// C's starting floor items next to the up stairs, from the item catalog.
pub(super) fn spawn_starting_floor_items(
    ruleset: &Ruleset,
    level: &DungeonLevel,
    arena: &mut EntityArena,
) {
    // Spawn starting floor items near stairs from declarative item catalog
    let item_coord1 =
        Coord::new(level.stairs_up.x + 1, level.stairs_up.y).unwrap_or(level.stairs_up);
    if let Some(it) = ruleset.create_item_record_by_id(
        ItemKindId::SILVER_SABER,
        ItemLocation::Floor(item_coord1),
        Buc::Uncursed,
    ) {
        arena.spawn_item(it);
    }

    let item_coord2 =
        Coord::new(level.stairs_up.x, level.stairs_up.y + 1).unwrap_or(level.stairs_up);
    if let Some(it) = ruleset.create_item_record_by_id(
        ItemKindId::POT_HEALING,
        ItemLocation::Floor(item_coord2),
        Buc::Blessed,
    ) {
        arena.spawn_item(it);
    }

    let item_coord3 =
        Coord::new(level.stairs_up.x + 1, level.stairs_up.y + 1).unwrap_or(level.stairs_up);
    if let Some(it) = ruleset.create_item_record_by_id(
        ItemKindId::BAG_OF_HOLDING,
        ItemLocation::Floor(item_coord3),
        Buc::Uncursed,
    ) {
        arena.spawn_item(it);
    }
}

/// The hero's record of her own hit points: the base values of a new game.
pub(super) fn starting_hero(player: &ActorRecord) -> nethacked_types::Hero {
    nethacked_types::Hero {
        base_hp: player.hp as i32,
        base_max_hp: player.max_hp as i32,
        polymorph: None,
        lycanthropy: None,
        afflictions: nethacked_types::AfflictionState::default(),
        skills: nethacked_types::SkillTree::default(),
        mount: None,
    }
}

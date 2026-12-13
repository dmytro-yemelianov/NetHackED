//! The monsters of the first level, moved out of `world.rs` by X1 (behaviour unchanged).
//! Lane `create` (C1) replaces this with C's `makemon` over the rooms
//! (mklev.c:939 `fill_ordinary_room`).

use nethacked_arena::{EntityArena, ItemId, ItemLocation};
use nethacked_data::ruleset::Ruleset;
use nethacked_data::{CharacterConfig, ItemKindId, MonsterSpeciesId};
use nethacked_dungeon::{DungeonLevel, RoomType};
use nethacked_types::{Buc, Coord};
use rand_chacha::ChaCha8Rng;

/// What the first level's rooms hold: a shopkeeper and goods in a shop, a goblin
/// in a normal room that is neither the first nor the last. Returns the shop goods
/// with their price.
pub(crate) fn fill_first_level(
    ruleset: &Ruleset,
    level: &DungeonLevel,
    arena: &mut EntityArena,
    rng: &mut ChaCha8Rng,
    config: &CharacterConfig,
    init_align: i32,
) -> Vec<(ItemId, u32)> {
    let mut unpaid_items = Vec::new();
    for (i, room) in level.rooms.iter().enumerate() {
        match room.room_type {
            RoomType::Shop => {
                spawn_shopkeeper(ruleset, arena, rng, config, room.center());
                unpaid_items.extend(spawn_shop_goods(ruleset, arena, room));
            }
            RoomType::Normal if i > 0 && i != level.rooms.len() - 1 => {
                spawn_goblin(ruleset, arena, rng, config, init_align, room.center());
            }
            _ => {}
        }
    }
    unpaid_items
}

/// The peaceful shopkeeper at the centre of a shop.
fn spawn_shopkeeper(
    ruleset: &Ruleset,
    arena: &mut EntityArena,
    rng: &mut ChaCha8Rng,
    config: &CharacterConfig,
    at: Coord,
) {
    let Some(mut sk) = ruleset.create_monster_record_by_id(MonsterSpeciesId::SHOPKEEPER, at, rng)
    else {
        return;
    };
    if let Some(sk_def) = ruleset.monster_by_id(MonsterSpeciesId::SHOPKEEPER) {
        sk.malign = nethacked_core::calculate_malign(
            sk_def.maligntyp,
            config.alignment,
            sk.is_peaceful,
            false,
            sk_def.peaceful_by_default,
            sk_def.always_hostile,
        );
    }
    arena.spawn_actor(sk);
}

/// The merchandise on the floor of a shop, with its price.
fn spawn_shop_goods(
    ruleset: &Ruleset,
    arena: &mut EntityArena,
    room: &nethacked_dungeon::Room,
) -> Vec<(ItemId, u32)> {
    let items_to_sell = [
        ItemKindId::POT_EXTRA_HEALING,
        ItemKindId::SCR_IDENTIFY,
        ItemKindId::LONG_SWORD,
        ItemKindId::WAN_STRIKING,
        ItemKindId::LEATHER_ARMOR,
    ];
    let mut unpaid = Vec::new();
    let mut off = 1;
    for &kind in &items_to_sell {
        let ix = (room.x1 + off).min(room.x2.saturating_sub(1));
        let iy = (room.y1 + 1).min(room.y2.saturating_sub(1));
        let ic = Coord::new_unchecked(ix, iy);
        if ic != room.center() {
            if let Some(item_rec) =
                ruleset.create_item_record_by_id(kind, ItemLocation::Floor(ic), Buc::Uncursed)
            {
                let cost = ruleset.item_by_id(kind).map(|it| it.cost).unwrap_or(30);
                unpaid.push((arena.spawn_item(item_rec), cost));
            }
        }
        off += 1;
    }
    unpaid
}

/// A goblin at the centre of a normal room.
fn spawn_goblin(
    ruleset: &Ruleset,
    arena: &mut EntityArena,
    rng: &mut ChaCha8Rng,
    config: &CharacterConfig,
    init_align: i32,
    at: Coord,
) {
    let Some(mut goblin) = ruleset.create_monster_record_by_id(MonsterSpeciesId::GOBLIN, at, rng)
    else {
        return;
    };
    if let Some(gob_def) = ruleset.monster_by_id(MonsterSpeciesId::GOBLIN) {
        let input =
            crate::peace::peace_input(gob_def, config.alignment, config.race, init_align, false);
        goblin.is_peaceful = crate::peace::roll_peace_minded(&input, rng);
        goblin.malign = nethacked_core::calculate_malign(
            gob_def.maligntyp,
            config.alignment,
            goblin.is_peaceful,
            false,
            gob_def.peaceful_by_default,
            gob_def.always_hostile,
        );
    }
    arena.spawn_actor(goblin);
}

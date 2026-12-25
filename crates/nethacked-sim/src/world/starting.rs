//! What a new world starts with, moved out of `world.rs`.

use nethacked_arena::ActorRecord;

/// The hero's record of her own hit points: the base values of a new game.
pub(super) fn starting_hero(player: &ActorRecord) -> nethacked_types::Hero {
    nethacked_types::Hero {
        base_hp: player.hp as i32,
        base_max_hp: player.max_hp as i32,
        ..Default::default()
    }
}

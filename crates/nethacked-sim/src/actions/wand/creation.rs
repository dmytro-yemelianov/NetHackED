//! The monsters a wand of create monster makes, and what births in a zap ask
//! of the world.

use nethacked_arena::{ActorRecord, ItemId};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_types::BranchId;

use crate::actions::wand_legacy::turn_to_dust;
use crate::events::GameEvent;
use crate::placement::hellish;
use crate::world::SimulationWorld;

pub(super) fn birth_context(
    player: Option<&ActorRecord>,
    turn: u64,
    branch: BranchId,
    level_difficulty: i32,
    in_mklev: bool,
) -> (
    nethacked_data::containers::ContainerContext,
    nethacked_data::generation::MonsterGenContext,
) {
    use nethacked_data::generation::{DungeonAlign, MonsterGenContext};
    let hero_level = player.map_or(1, |p| p.level);
    (
        nethacked_data::containers::ContainerContext {
            hero_level,
            level_difficulty: level_difficulty as u32,
            moves: turn,
            in_mklev,
        },
        MonsterGenContext {
            hero_level: hero_level.min(i32::MAX as u32) as i32,
            level_difficulty,
            in_hell: hellish(branch),
            align: if branch == BranchId::GnomishMines {
                DungeonAlign::Lawful
            } else {
                DungeonAlign::None
            },
            temperature: 0,
        },
    )
}

impl SimulationWorld {
    /// The zap of a wand of create monster, its charge spent: one monster,
    /// or one time in 23 two to eight. The wand shows itself when the hero
    /// sees one of them come.
    // C: zap.c zapnodir
    pub(crate) fn zap_create_monster(&mut self, wand: ItemId, events: &mut Vec<GameEvent>) {
        let cnt = if self.rn2(23) != 0 {
            1
        } else {
            self.rn1(7, 2) as u32
        };
        if self.create_critters(cnt, None, events) {
            self.zapnodir_learns(wand);
        }
        turn_to_dust(self, wand, events);
        self.scheduler.hero_act(NORMAL_SPEED);
    }
}

//! The owned definition of a player character role.

use nethacked_arena::ActorSpecies;
use nethacked_types::Alignment;
use serde::{Deserialize, Serialize};

use crate::choice_ok::stats_of;
use crate::pantheons::get_pantheon_for_role;
use crate::role_tables::RoleSpells;
use crate::roles::{RoleId, RoleSpec};
#[cfg(feature = "schema")]
use crate::ruleset::OriginalMonsterSchema;
use crate::ruleset::{role_monster, vanilla_starting_items, QuestDef, StartingItem};
use nethacked_core::quest::get_role_quest_config;

/// Owned definition of a player character role.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RoleDef {
    pub id: RoleId,
    /// Source role.mnum for original, unpolymorphed byhero placement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<OriginalMonsterSchema>"))]
    pub original_monster: Option<ActorSpecies>,
    pub name: String,
    pub base_hp: u32,
    pub ac: i32,
    pub speed: u32,
    pub default_alignment: Alignment,
    /// The fixed items of the role's kit, for packs. The game gives C's kit
    /// ([`role_kit`](crate::role_kit)) through the simulation's `ini_inv`.
    pub starting_items: Vec<StartingItem>,
    pub pantheon: [String; 3],
    pub quest: Option<QuestDef>,
    /// NetHack 5.0 C `urole.initrecord` (`role.c`, `attrib.c:1094`).
    #[serde(default = "default_initial_alignment_record")]
    pub initial_alignment_record: i32,
    /// How the role casts (`role.c`). A pack that says nothing has no penalty
    /// and no spell of its own.
    #[serde(default, skip_serializing_if = "RoleSpells::is_none")]
    pub spells: RoleSpells,
}

fn default_initial_alignment_record() -> i32 {
    10
}

/// The definition of one of C's roles.
pub(crate) fn vanilla_role(role: &RoleSpec) -> RoleDef {
    let starting_items = vanilla_starting_items(role.id);
    let pantheon = get_pantheon_for_role(role.id);
    let quest = get_role_quest_config(stats_of(role.id).name).map(|q| QuestDef {
        leader: q.leader_name.to_string(),
        nemesis: q.nemesis_name.to_string(),
        guardian: q.guardian_name.to_string(),
        artifact: q.artifact_name.to_string(),
        home_desc: q.home_desc.to_string(),
        goal_desc: q.goal_desc.to_string(),
    });

    RoleDef {
        id: role.id,
        original_monster: Some(ActorSpecies::Vanilla(
            role_monster(role.id).c_name().to_owned(),
        )),
        name: role.name.to_string(),
        base_hp: role.base_hp,
        ac: role.ac,
        speed: role.speed,
        default_alignment: role.default_alignment,
        starting_items,
        pantheon: [
            pantheon.lawful.name,
            pantheon.neutral.name,
            pantheon.chaotic.name,
        ],
        quest,
        initial_alignment_record: role.initial_alignment_record,
        spells: crate::roles::role_stats(role.name).map_or_else(Default::default, |r| r.spells),
    }
}

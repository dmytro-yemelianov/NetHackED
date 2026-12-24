//! The owned definition of a player character role.

use nethacked_arena::ActorSpecies;
use nethacked_types::Alignment;
use serde::{Deserialize, Serialize};

use crate::roles::RoleId;
#[cfg(feature = "schema")]
use crate::ruleset::OriginalMonsterSchema;
use crate::ruleset::{QuestDef, StartingItem};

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
}

fn default_initial_alignment_record() -> i32 {
    10
}

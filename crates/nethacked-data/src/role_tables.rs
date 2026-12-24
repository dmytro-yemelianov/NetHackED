//! C role and race tables (`roles[]`, `races[]` in src/role.c), generated
//! by scripts/extract/gen_rust.py.

use crate::items::ItemKindId;
use crate::monsters::MonsterSpeciesId;
use serde::{Deserialize, Serialize};

use crate::roles::{RaceId, RoleId};

/// C `struct RoleAdvance` (you.h:23): HP or energy gained at creation
/// (`in*`), per level below `xlev` (`lo*`) and from `xlev` on (`hi*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Advance {
    pub infix: i32,
    pub inrnd: i32,
    pub lofix: i32,
    pub lornd: i32,
    pub hifix: i32,
    pub hirnd: i32,
}

/// The attribute a role casts with: C `A_INT` or `A_WIS`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SpellStat {
    #[default]
    Int,
    Wis,
}

/// C `struct Role`'s spell statistics (you.h:224-231).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RoleSpells {
    /// Base spellcasting penalty.
    pub spelbase: i32,
    /// Penalty (-bonus) for healing spells.
    pub spelheal: i32,
    /// Penalty for wearing any shield.
    pub spelshld: i32,
    /// Penalty for wearing metal armour.
    pub spelarmr: i32,
    /// The attribute used.
    pub spelstat: SpellStat,
    /// The spell the role excels at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spelspec: Option<ItemKindId>,
    /// Penalty (-bonus) for that spell.
    pub spelsbon: i32,
}

impl RoleSpells {
    /// No penalty and no spell of its own: a pack's role that says nothing.
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }
}

/// Per-role attribute and advancement data from C `roles[]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoleStats {
    pub name: &'static str,
    /// C `name.f`: the role's name for a female hero, when it has one.
    pub name_female: Option<&'static str>,
    /// C `allow` has both `ROLE_MALE` and `ROLE_FEMALE`.
    pub both_genders: bool,
    /// C `rank[]`: the titles by rank (`xlev_to_rank`).
    pub ranks: [Rank; 9],
    /// C `*_abil[]` (attrib.c): intrinsics gained with experience levels.
    pub abilities: &'static [LevelAbility],
    /// Str, Int, Wis, Dex, Con, Cha starting minimums.
    pub attr_base: [i32; 6],
    /// Weights for distributing the remaining attribute points.
    pub attr_dist: [i32; 6],
    pub hp: Advance,
    pub energy: Advance,
    /// Experience level where advancement switches from `lo*` to `hi*`.
    pub xlev: u32,
    pub initial_record: i32,
    pub spells: RoleSpells,
    /// C `petnum`: the pet the role always starts with; `None` is `NON_PM`,
    /// the player's choice or chance.
    pub pet: Option<MonsterSpeciesId>,
}

/// Per-race attribute limits and advancement from C `races[]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RaceStats {
    pub noun: &'static str,
    /// C `adj`, e.g. "elven".
    pub adjective: &'static str,
    /// C `elf_abil[]`, `orc_abil[]`, ... (attrib.c).
    pub abilities: &'static [LevelAbility],
    pub attr_min: [i32; 6],
    /// `STR18(100)` = 118 for 18/100 strength.
    pub attr_max: [i32; 6],
    pub hp: Advance,
    pub energy: Advance,
}

/// C `struct RoleName` in `roles[].rank[]`: a title and its female form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rank {
    pub male: &'static str,
    pub female: Option<&'static str>,
}

/// C `struct innate` (attrib.c): from experience level `level` the hero has
/// `property` (C `H<property>`, lower case: "stealth", "fast", ...), with
/// "You feel `gain`!" when it comes and "You feel `lose`!" (or "less
/// `gain`") when it goes; an empty word says nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelAbility {
    pub level: u32,
    pub property: &'static str,
    pub gain: &'static str,
    pub lose: &'static str,
}

include!("generated/roles.rs");

/// C role data by role name (case-insensitive; "Archaeologist" = C "Archeologist").
pub fn role_stats(name: &str) -> Option<&'static RoleStats> {
    let name = if name.eq_ignore_ascii_case("archaeologist") {
        "archeologist"
    } else {
        name
    };
    ROLE_STATS
        .iter()
        .find(|r| r.name.eq_ignore_ascii_case(name))
}

/// C race data for a [`RaceId`].
pub fn race_stats(race: RaceId) -> &'static RaceStats {
    let noun = match race {
        RaceId::Human => "human",
        RaceId::Elf => "elf",
        RaceId::Dwarf => "dwarf",
        RaceId::Gnome => "gnome",
        RaceId::Orc => "orc",
    };
    RACE_STATS
        .iter()
        .find(|r| r.noun == noun)
        .expect("every RaceId has a C race")
}

/// C `xlev_to_rank` (botl.c): experience level 1..30 to rank 0..8.
pub fn xlev_to_rank(xlev: u32) -> usize {
    match xlev {
        ..=2 => 0,
        3..=30 => (xlev as usize + 2) / 4,
        _ => 8,
    }
}

/// C `rank_of` (botl.c): the hero's title at experience level `xl`; the
/// female title where C has one.
pub fn rank_title(role: RoleId, xl: u32, female: bool) -> &'static str {
    role_stats(&format!("{role:?}")).map_or("Player", |r| rank_of(r, xl, female))
}

/// C `rank_of` over a role's table (every C rank has a male title, so the
/// fallback to the role name is never reached).
pub fn rank_of(role: &RoleStats, xl: u32, female: bool) -> &'static str {
    let rank = role.ranks[xlev_to_rank(xl)];
    female.then_some(rank.female).flatten().unwrap_or(rank.male)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_titles_from_c() {
        assert_eq!(rank_title(RoleId::Valkyrie, 1, true), "Stripling");
        assert_eq!(rank_title(RoleId::Valkyrie, 10, true), "Woman-at-arms");
        assert_eq!(rank_title(RoleId::Valkyrie, 14, true), "Warrior");
        assert_eq!(rank_title(RoleId::Knight, 1, false), "Gallant");
        assert_eq!(rank_title(RoleId::Knight, 22, false), "Chevalier");
        assert_eq!(rank_title(RoleId::Knight, 22, true), "Chevaliere");
        assert_eq!(rank_title(RoleId::Knight, 30, false), "Paladin");
        assert_eq!(rank_title(RoleId::Archaeologist, 5, false), "Field Worker");
    }
}

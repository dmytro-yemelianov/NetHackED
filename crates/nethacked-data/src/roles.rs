//! NetHack Role and Race definitions and character generator.

use nethacked_arena::{ActorId, ActorRecord, EntityArena};
use nethacked_types::{Alignment, Coord, Intrinsics, ItemClass, Skill, SkillClass, SkillLevel};
use serde::{Deserialize, Serialize};

/// Classic NetHack Player Roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum RoleId {
    Valkyrie,
    Wizard,
    Barbarian,
    Rogue,
    Knight,
    Monk,
    Healer,
    Tourist,
    Archaeologist,
}

/// Player Character Races.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum RaceId {
    #[default]
    Human,
    Elf,
    Dwarf,
    Gnome,
    Orc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Gender {
    Male,
    Female,
}

/// Declarative specification of a player class/role.
#[derive(Debug, Clone, Serialize)]
pub struct RoleSpec {
    pub id: RoleId,
    pub name: &'static str,
    pub base_hp: u32,
    pub ac: i32,
    pub speed: u32,
    pub default_alignment: Alignment,
    /// NetHack 5.0 C `urole.initrecord` (`role.c`, `attrib.c:1094`).
    pub initial_alignment_record: i32,
}

pub static ROLES: &[RoleSpec] = &[
    RoleSpec {
        id: RoleId::Valkyrie,
        name: "Valkyrie",
        base_hp: 18,
        ac: 10,
        speed: 12,
        default_alignment: Alignment::Neutral,
        initial_alignment_record: 0,
    },
    RoleSpec {
        id: RoleId::Wizard,
        name: "Wizard",
        base_hp: 12,
        ac: 10,
        speed: 12,
        default_alignment: Alignment::Neutral,
        initial_alignment_record: 0,
    },
    RoleSpec {
        id: RoleId::Barbarian,
        name: "Barbarian",
        base_hp: 20,
        ac: 10,
        speed: 12,
        default_alignment: Alignment::Chaotic,
        initial_alignment_record: 10,
    },
    RoleSpec {
        id: RoleId::Rogue,
        name: "Rogue",
        base_hp: 14,
        ac: 10,
        speed: 12,
        default_alignment: Alignment::Chaotic,
        initial_alignment_record: 10,
    },
    RoleSpec {
        id: RoleId::Knight,
        name: "Knight",
        base_hp: 16,
        ac: 10,
        speed: 12,
        default_alignment: Alignment::Lawful,
        initial_alignment_record: 10,
    },
    RoleSpec {
        id: RoleId::Monk,
        name: "Monk",
        base_hp: 14,
        ac: 10,
        speed: 12,
        default_alignment: Alignment::Neutral,
        initial_alignment_record: 10,
    },
    RoleSpec {
        id: RoleId::Healer,
        name: "Healer",
        base_hp: 14,
        ac: 10,
        speed: 12,
        default_alignment: Alignment::Neutral,
        initial_alignment_record: 10,
    },
    RoleSpec {
        id: RoleId::Tourist,
        name: "Tourist",
        base_hp: 10,
        ac: 10,
        speed: 12,
        default_alignment: Alignment::Neutral,
        initial_alignment_record: 0,
    },
    RoleSpec {
        id: RoleId::Archaeologist,
        name: "Archaeologist",
        base_hp: 14,
        ac: 10,
        speed: 12,
        default_alignment: Alignment::Lawful,
        initial_alignment_record: 10,
    },
];

/// Weapon skills a role starts with above Unskilled (everything else is
/// Unskilled): C `skill_init` (weapon.c:1751-1761) over the fixed entries of
/// [`role_kit`](crate::role_kit) (of a Barbarian's two kits, the first). Every
/// kit object with a skill, ammunition aside, starts Basic; a role whose
/// bare-handed maximum exceeds Expert starts Basic bare-handed (weapon.c:1784).
/// Spell skills and riding are not modelled. K1 replaces this with
/// `skill_init` over the hero's inventory.
pub fn starting_skills(role: RoleId) -> Vec<(SkillClass, SkillLevel)> {
    let mut out: Vec<(SkillClass, SkillLevel)> = Vec::new();
    for entry in crate::role_kit(role) {
        let Some((skill, negated)) = entry.trotyp.and_then(crate::item_skill_id) else {
            continue;
        };
        // C is_ammo: Weapon or Gem class, skill -P_BOW..-P_CROSSBOW.
        let ammo = negated
            && matches!(entry.trclass, ItemClass::Weapon | ItemClass::Gem)
            && matches!(skill, Skill::Bow | Skill::Sling | Skill::Crossbow);
        if !ammo && !out.iter().any(|(s, _)| *s == skill) {
            out.push((skill, SkillLevel::Basic));
        }
    }
    if crate::role_skill_max(role, Skill::BareHanded) > SkillLevel::Expert {
        out.push((Skill::BareHanded, SkillLevel::Basic));
    }
    out
}

/// Specification of a race and its passive intrinsics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaceSpec {
    pub id: RaceId,
    pub name: &'static str,
    pub intrinsics: Intrinsics,
}

pub static RACES: &[RaceSpec] = &[
    RaceSpec {
        id: RaceId::Human,
        name: "Human",
        intrinsics: Intrinsics::empty(),
    },
    RaceSpec {
        id: RaceId::Elf,
        name: "Elf",
        intrinsics: Intrinsics::empty().with_see_invisible(),
    },
    RaceSpec {
        id: RaceId::Dwarf,
        name: "Dwarf",
        intrinsics: Intrinsics::empty(),
    },
    RaceSpec {
        id: RaceId::Gnome,
        name: "Gnome",
        intrinsics: Intrinsics::empty(),
    },
    RaceSpec {
        id: RaceId::Orc,
        name: "Orc",
        intrinsics: Intrinsics::empty().with_poison_resistance(),
    },
];

pub fn get_role(id: RoleId) -> &'static RoleSpec {
    ROLES.iter().find(|r| r.id == id).expect("Role must exist")
}

pub fn get_race(id: RaceId) -> &'static RaceSpec {
    RACES.iter().find(|r| r.id == id).expect("Race must exist")
}

/// C `urace.lovemask` (`role.c`: human :594, elf :614, dwarf :634, gnome :654, orc :674).
pub fn race_lovemask(hero: RaceId) -> &'static [RaceId] {
    match hero {
        RaceId::Human => &[],
        RaceId::Elf => &[RaceId::Elf],
        RaceId::Dwarf | RaceId::Gnome => &[RaceId::Dwarf, RaceId::Gnome],
        RaceId::Orc => &[],
    }
}

/// C `urace.hatemask` (`role.c`: human :595, elf :615, dwarf :635, gnome :655, orc :675).
pub fn race_hatemask(hero: RaceId) -> &'static [RaceId] {
    match hero {
        RaceId::Human => &[RaceId::Gnome, RaceId::Orc],
        RaceId::Elf | RaceId::Dwarf => &[RaceId::Orc],
        RaceId::Gnome => &[RaceId::Human],
        RaceId::Orc => &[RaceId::Human, RaceId::Elf, RaceId::Dwarf],
    }
}

/// C `race_peaceful(ptr)` (mondata.h:119): the monster's race flag is in the
/// hero race's love mask.
pub fn race_peaceful(hero: RaceId, monster_race: Option<RaceId>) -> bool {
    monster_race.is_some_and(|r| race_lovemask(hero).contains(&r))
}

/// C `race_hostile(ptr)` (mondata.h:118): the monster's race flag is in the
/// hero race's hate mask.
pub fn race_hostile(hero: RaceId, monster_race: Option<RaceId>) -> bool {
    monster_race.is_some_and(|r| race_hatemask(hero).contains(&r))
}

/// User-selected character creation profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterConfig {
    pub name: String,
    pub role: RoleId,
    pub race: RaceId,
    pub gender: Gender,
    pub alignment: Alignment,
}

impl Default for CharacterConfig {
    fn default() -> Self {
        Self {
            name: "Hero".to_string(),
            role: RoleId::Valkyrie,
            race: RaceId::Human,
            gender: Gender::Female,
            alignment: Alignment::Neutral,
        }
    }
}

/// Spawns the player actor into the entity arena. Her starting inventory is
/// C's kit ([`role_kit`](crate::role_kit)), which the simulation gives her
/// (C `ini_inv`).
pub fn spawn_player_character(
    config: &CharacterConfig,
    coord: Coord,
    arena: &mut EntityArena,
) -> ActorId {
    let role = get_role(config.role);

    let actor = ActorRecord {
        sex: Some(match config.gender {
            Gender::Male => nethacked_arena::ActorSex::Male,
            Gender::Female => nethacked_arena::ActorSex::Female,
        }),
        species: None,
        name: config.name.clone(),
        is_unique: true,
        coord,
        hp: role.base_hp,
        max_hp: role.base_hp,
        ac: role.ac,
        level: 1,
        speed: role.speed,
        movement: 0,
        alignment: config.alignment,
        // The hero's properties are the sim's HeroProps (C u.uprops); a
        // race's arrive through adjabil (C u_init.c:999).
        intrinsics: Intrinsics::empty(),
        is_player: true,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
    };
    arena.spawn_actor(actor)
}

/// Spawns an initial companion pet (Little Dog or Kitten) adjacent to the hero.
pub fn spawn_starting_pet(
    rng: &mut impl rand::Rng,
    role: RoleId,
    hero_coord: Coord,
    arena: &mut EntityArena,
) -> Option<ActorId> {
    let species = match role {
        RoleId::Wizard | RoleId::Healer => crate::monsters::MonsterSpeciesId::KITTEN,
        _ => crate::monsters::MonsterSpeciesId::LITTLE_DOG,
    };
    let pet_coord = hero_coord
        .step(nethacked_types::Direction::East)
        .unwrap_or(hero_coord);
    let pet_record = crate::monsters::create_monster_record(species, pet_coord, rng);
    Some(arena.spawn_actor(pet_record))
}

pub use crate::role_tables::{
    race_stats, rank_of, rank_title, role_stats, xlev_to_rank, Advance, LevelAbility, RaceStats,
    Rank, RoleStats,
};

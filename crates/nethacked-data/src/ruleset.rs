//! Owned game definition types, vanilla ruleset generator, and indexed accessors.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::monsters::{compute_monster_hp, monster_spawn_level, MonsterSpawnContext};
use nethacked_arena::{
    ActorId, ActorRecord, ActorSex, ActorSpecies, EntityArena, ItemLocation, ItemRecord,
};
use nethacked_core::ac::ArmorSlot;
use nethacked_core::quest::get_role_quest_config;
use nethacked_types::{
    Alignment, Attack, Buc, Coord, Intrinsics, ItemClass, ItemDefinition, MonsterAbility,
    SkillClass, SkillLevel,
};
use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::items::{get_item_archetype, ItemKindId, WandDir, ITEM_CATALOG};
use crate::monsters::{
    AiBehavior, CorpseThawPolicy, CorpseTimeoutPolicy, MonsterSize, MonsterSound, MonsterSpeciesId,
    BESTIARY,
};
use crate::pantheons::get_pantheon_for_role;
use crate::roles::{starting_skills, CharacterConfig, RaceId, RoleId, RACES, ROLES};

/// Owned definition of a monster species.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MonsterDef {
    #[serde(default)]
    pub id: Option<MonsterSpeciesId>,
    pub name: String,
    pub glyph: char,
    /// Source timeout policy. Legacy definitions omit it and remain ordinary;
    /// no canonical ID or display-name fallback overrides an owned definition.
    #[serde(default, skip_serializing_if = "CorpseTimeoutPolicy::is_ordinary")]
    pub corpse_timeout_policy: CorpseTimeoutPolicy,
    /// Owned ice-box thaw assignment; absent legacy fields are ordinary.
    #[serde(default, skip_serializing_if = "CorpseThawPolicy::is_ordinary")]
    pub corpse_thaw_policy: CorpseThawPolicy,
    pub base_hp: u32,
    pub max_hp: u32,
    /// Sample C-style HP at spawn; absent in old definitions means fixed HP.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sample_hp: bool,
    pub ac: i32,
    pub level: u32,
    pub speed: u32,
    pub alignment: Alignment,
    pub intrinsics: Intrinsics,
    pub attacks: Vec<Attack>,
    pub size: MonsterSize,
    #[serde(default, skip_serializing_if = "is_zero_weight")]
    pub body_weight: u32,
    #[serde(default, skip_serializing_if = "is_zero_weight")]
    pub corpse_nutrition: u32,
    pub peaceful_by_default: bool,
    pub always_hostile: bool,
    pub maligntyp: i8,
    pub msound: MonsterSound,
    pub m2_race: Option<RaceId>,
    pub is_human: bool,
    pub is_unique: bool,
    pub mindless: bool,
    pub ai_behavior: AiBehavior,
    pub abilities: Vec<MonsterAbility>,
    /// C `difficulty` (monsters.h): rndmonst() keeps species within the level's range.
    #[serde(default)]
    pub difficulty: u32,
    /// C `G_FREQ` weight for random generation; 0 = never generated at random.
    #[serde(default)]
    pub frequency: u32,
    /// C `G_*` flags, lowercase without prefix (`nogen`, `uniq`, `hell`, `nohell`, `genocide`, ...).
    #[serde(default)]
    pub gen_flags: Vec<String>,
    /// C `M1_*`/`M2_*`/`M3_*` flags, lowercase without prefix (`fly`, `nasty`, ...).
    #[serde(default)]
    pub flags: Vec<String>,
}

impl MonsterDef {
    pub fn actor_species(&self) -> ActorSpecies {
        match self.id {
            Some(id) => ActorSpecies::Vanilla(id.c_name().to_owned()),
            None => ActorSpecies::Custom(self.name.to_ascii_lowercase()),
        }
    }

    /// Construct a record with HP already determined (including bones).
    pub fn create_record_with_hp(
        &self,
        coord: Coord,
        hp: u32,
        max_hp: u32,
        level: u32,
    ) -> ActorRecord {
        ActorRecord {
            sex: self.fixed_sex(),
            species: Some(self.actor_species()),
            name: self.name.clone(),
            coord,
            hp,
            max_hp,
            ac: self.ac,
            level,
            speed: self.speed,
            movement: 0,
            alignment: self.alignment,
            intrinsics: self.intrinsics,
            is_player: false,
            is_unique: self.is_unique,
            is_dead: false,
            is_tame: self.ai_behavior == AiBehavior::CompanionPet,
            tameness: if self.ai_behavior == AiBehavior::CompanionPet {
                5
            } else {
                0
            },
            abilities: self.abilities.clone(),
            is_peaceful: self.peaceful_by_default,
            mspec_used: 0,
            malign: 0,
            is_fleeing: false,
            is_cancelled: false,
        }
    }

    /// Fixed sex from the owned C M2_* flags, with makemon's female-first precedence.
    pub fn fixed_sex(&self) -> Option<ActorSex> {
        if self.has_flag("female") {
            Some(ActorSex::Female)
        } else if self.has_flag("male") {
            Some(ActorSex::Male)
        } else if self.has_flag("neuter") {
            Some(ActorSex::Neuter)
        } else {
            None
        }
    }

    /// C makemon.c:1258–1279, after HP; variable-sex species consume rn2(2).
    pub fn sample_sex(&self, rng: &mut impl Rng) -> ActorSex {
        self.try_sample_sex(|draw| Ok::<_, std::convert::Infallible>(draw.sample(rng)))
            .unwrap()
    }

    /// Fallible sex sampling; fixed flags request no entropy.
    pub fn try_sample_sex<E>(
        &self,
        mut sample: impl FnMut(crate::monsters::MonsterDraw) -> Result<u32, E>,
    ) -> Result<ActorSex, E> {
        Ok(match self.fixed_sex() {
            Some(sex) => sex,
            None if sample(crate::monsters::MonsterDraw::Below(2))? == 0 => ActorSex::Male,
            None => ActorSex::Female,
        })
    }

    /// Does the species carry the C monster flag `flag` (e.g. `"nasty"` for `M2_NASTY`)?
    pub fn has_flag(&self, flag: &str) -> bool {
        self.flags.iter().any(|f| f == flag)
    }
}

impl MonsterDef {
    /// Returns whether this monster is an undead species (skeleton, vampire, lich, master lich, ghost, zombie).
    pub fn is_undead(&self) -> bool {
        matches!(
            self.name.to_lowercase().as_str(),
            "skeleton" | "vampire" | "lich" | "master lich" | "ghost" | "zombie"
        )
    }

    /// Returns whether this monster is a demon species.
    pub fn is_demon(&self) -> bool {
        self.name.to_lowercase().contains("demon")
    }

    /// Returns whether this monster is considered demon or undead (e.g. for holy damage bonuses).
    pub fn is_demon_or_undead(&self) -> bool {
        self.is_demon() || self.is_undead()
    }

    /// Returns whether this monster is a temple priest or priest archetype.
    pub fn is_priest(&self) -> bool {
        self.name.to_lowercase().contains("priest")
    }

    /// Pet promotion tier for canine and feline pets (1 = little dog / kitten, 2 = dog / housecat, 3 = large dog / large cat).
    pub fn pet_tier(&self) -> Option<u32> {
        let n = self.name.to_lowercase();
        if n.contains("little dog") || n.contains("kitten") {
            Some(1)
        } else if n.contains("large dog") || n.contains("large cat") {
            Some(3)
        } else if n.contains("dog") || n.contains("housecat") {
            Some(2)
        } else {
            None
        }
    }
}

/// Owned definition of armor slot and base AC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ArmorDef {
    pub slot: ArmorSlot,
    pub base_ac: i32,
    /// C `a_can` (objects.h `oc2` for armor): magic cancellation level 0..=3.
    #[serde(default)]
    pub magic_cancellation: u32,
}

/// Owned definition of an item archetype.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(from = "ItemDefWire", into = "ItemDefWire")]
pub struct ItemDef {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unique: bool,
    #[serde(default)]
    pub id: Option<ItemKindId>,
    pub name: String,
    pub class: ItemClass,
    pub weight: u32,
    pub cost: u32,
    pub damage_small: (u32, u32),
    pub damage_large: (u32, u32),
    pub ac_bonus: i32,
    pub is_container: bool,
    pub is_bag_of_holding: bool,
    pub oc_magic: bool,
    pub wand_dir: Option<WandDir>,
    pub nutrition: u32,
    /// Owned C `oc_delay`; absent legacy metadata means zero, without static fallback.
    /// Zero is omitted to preserve legacy canonical JSON and hashes.
    #[serde(default, skip_serializing_if = "is_zero_weight")]
    pub oc_delay: u32,
    /// C `oc_oprop`, owned; absent never falls back to the catalog. Wire key `worn_property`.
    #[serde(rename = "worn_property", skip_serializing_if = "Option::is_none")]
    pub oprop: Option<crate::props::Prop>,
    /// Armor slot and C base AC (from `nethacked_core::ac` table); `None` for non-armor.
    pub armor: Option<ArmorDef>,
    /// Missing metadata preserves the old fixed factory behavior and hash.
    #[serde(
        default,
        skip_serializing_if = "crate::item_init::ItemInitProfile::is_fixed"
    )]
    pub initialization: crate::item_init::ItemInitProfile,
    /// Owned C oc_prob; custom definitions opt into content selection explicitly.
    #[serde(default)]
    pub generation_weight: u32,
    /// Serialization provenance: only omitted legacy weights use C-ID room fallback.
    /// Direct definitions and newly authored packs keep explicit zero authoritative.
    #[serde(skip)]
    #[cfg_attr(feature = "schema", schemars(skip))]
    pub generation_weight_missing: bool,
}

fn is_zero_weight(value: &u32) -> bool {
    *value == 0
}

// Wire representation retains omitted-versus-explicit-zero weights.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct ItemDefWire {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unique: bool,
    #[serde(default)]
    pub id: Option<ItemKindId>,
    pub name: String,
    pub class: ItemClass,
    pub weight: u32,
    pub cost: u32,
    pub damage_small: (u32, u32),
    pub damage_large: (u32, u32),
    pub ac_bonus: i32,
    pub is_container: bool,
    pub is_bag_of_holding: bool,
    pub oc_magic: bool,
    pub wand_dir: Option<WandDir>,
    pub nutrition: u32,
    /// Owned C `oc_delay`; absent legacy metadata means zero, without static fallback.
    /// Zero is omitted to preserve legacy canonical JSON and hashes.
    #[serde(default, skip_serializing_if = "is_zero_weight")]
    pub oc_delay: u32,
    /// C `oc_oprop`, owned; absent never falls back to the catalog. Wire key `worn_property`.
    #[serde(rename = "worn_property", skip_serializing_if = "Option::is_none")]
    pub oprop: Option<crate::props::Prop>,
    /// Armor slot and C base AC (from `nethacked_core::ac` table); `None` for non-armor.
    pub armor: Option<ArmorDef>,
    /// Missing metadata preserves the old fixed factory behavior and hash.
    #[serde(
        default,
        skip_serializing_if = "crate::item_init::ItemInitProfile::is_fixed"
    )]
    pub initialization: crate::item_init::ItemInitProfile,
    /// Owned C oc_prob; custom definitions opt into content selection explicitly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation_weight: Option<u32>,
}

impl From<ItemDefWire> for ItemDef {
    fn from(w: ItemDefWire) -> Self {
        Self {
            unique: w.unique,
            id: w.id,
            name: w.name,
            class: w.class,
            weight: w.weight,
            cost: w.cost,
            damage_small: w.damage_small,
            damage_large: w.damage_large,
            ac_bonus: w.ac_bonus,
            is_container: w.is_container,
            is_bag_of_holding: w.is_bag_of_holding,
            oc_magic: w.oc_magic,
            wand_dir: w.wand_dir,
            nutrition: w.nutrition,
            oc_delay: w.oc_delay,
            oprop: w.oprop,
            armor: w.armor,
            initialization: w.initialization,
            generation_weight: w.generation_weight.unwrap_or_default(),
            generation_weight_missing: w.generation_weight.is_none(),
        }
    }
}
impl From<ItemDef> for ItemDefWire {
    fn from(d: ItemDef) -> Self {
        Self {
            unique: d.unique,
            id: d.id,
            name: d.name,
            class: d.class,
            weight: d.weight,
            cost: d.cost,
            damage_small: d.damage_small,
            damage_large: d.damage_large,
            ac_bonus: d.ac_bonus,
            is_container: d.is_container,
            is_bag_of_holding: d.is_bag_of_holding,
            oc_magic: d.oc_magic,
            wand_dir: d.wand_dir,
            nutrition: d.nutrition,
            oc_delay: d.oc_delay,
            oprop: d.oprop,
            armor: d.armor,
            initialization: d.initialization,
            generation_weight: (!d.generation_weight_missing || d.generation_weight != 0)
                .then_some(d.generation_weight),
        }
    }
}

impl ItemDef {
    /// Authored weights override legacy omission, including explicit zero.
    pub fn set_generation_weight(&mut self, weight: u32) {
        self.generation_weight = weight;
        self.generation_weight_missing = false;
    }

    /// Canonical weapon skill associated with this item archetype.
    pub fn weapon_skill(&self) -> Option<SkillClass> {
        let n = self.name.to_lowercase();
        if n.contains("dagger") {
            Some(SkillClass::Dagger)
        } else if n.contains("short sword") {
            Some(SkillClass::ShortSword)
        } else if n.contains("long sword") || n.contains("excalibur") || n.contains("vorpal blade")
        {
            Some(SkillClass::LongSword)
        } else if n.contains("crossbow") {
            Some(SkillClass::Crossbow)
        } else if n.contains("bow") {
            Some(SkillClass::Bow)
        } else if n.contains("club") {
            Some(SkillClass::Club)
        } else {
            None
        }
    }

    /// Returns the weapon base dice (small, large) for melee combat.
    pub fn weapon_damage_dice(&self) -> Option<(u32, u32)> {
        if self.damage_small.1 > 0 || self.damage_large.1 > 0 {
            Some((self.damage_small.1, self.damage_large.1))
        } else {
            None
        }
    }

    /// Returns whether consuming this item breaks vegetarian conduct (meat, corpse, tripe, etc.).
    pub fn is_meat(&self) -> bool {
        let n = self.name.to_lowercase();
        n.contains("corpse") || n.contains("tripe") || n.contains("meat")
    }

    /// Returns whether this item is a light source (lamp, lantern, candle).
    pub fn is_light_source(&self) -> bool {
        let n = self.name.to_lowercase();
        n.contains("lamp") || n.contains("lantern") || n.contains("candle")
    }

    /// Returns the light emission radius of this light source.
    pub fn light_radius(&self) -> u32 {
        let n = self.name.to_lowercase();
        if n.contains("lantern") {
            3
        } else if n.contains("candle") {
            1
        } else if n.contains("lamp") {
            2
        } else {
            0
        }
    }
}

/// Starting item grant for a player role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct StartingItem {
    pub item: String,
    #[serde(default)]
    pub spe: Option<i8>,
}

/// Quest trial configuration for a player role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct QuestDef {
    pub leader: String,
    pub nemesis: String,
    pub guardian: String,
    pub artifact: String,
    pub home_desc: String,
    pub goal_desc: String,
}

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
    pub skills: Vec<(SkillClass, SkillLevel)>,
    pub pantheon: [String; 3],
    pub quest: Option<QuestDef>,
    /// NetHack 5.0 C `urole.initrecord` (`role.c`, `attrib.c:1094`).
    #[serde(default = "default_initial_alignment_record")]
    pub initial_alignment_record: i32,
}

fn default_initial_alignment_record() -> i32 {
    10
}

/// Owned definition of a player character race.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RaceDef {
    pub id: RaceId,
    pub name: String,
    pub intrinsics: Intrinsics,
}

/// Metadata header for a rule pack or ruleset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PackManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub description: String,
}

/// Mechanics parameters section (reserved for P2).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MechanicsSection {}

/// Reference and integrity hash for a ruleset.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RulesetRef {
    pub id: String,
    pub version: String,
    pub hash: String,
}

impl RulesetRef {
    pub fn vanilla() -> Self {
        Self {
            id: "vanilla".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            hash: "vanilla".to_string(),
        }
    }
}

impl Default for RulesetRef {
    fn default() -> Self {
        Self::vanilla()
    }
}

#[derive(Debug, Clone, Default)]
struct RulesetIndex {
    monsters_by_name: HashMap<String, usize>,
    monsters_by_id: HashMap<MonsterSpeciesId, usize>,
    items_by_name: HashMap<String, usize>,
    items_by_id: HashMap<ItemKindId, usize>,
    roles_by_id: HashMap<RoleId, usize>,
    races_by_id: HashMap<RaceId, usize>,
}

/// Complete, self-contained game ruleset containing all entities, tables, and roles.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Ruleset {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artifacts: Vec<crate::artifacts::ArtifactDef>,
    pub manifest: PackManifest,
    pub monsters: Vec<MonsterDef>,
    pub items: Vec<ItemDef>,
    pub roles: Vec<RoleDef>,
    pub races: Vec<RaceDef>,
    #[serde(default)]
    pub mechanics: MechanicsSection,
    #[serde(skip)]
    index: RulesetIndex,
}

impl PartialEq for Ruleset {
    fn eq(&self, other: &Self) -> bool {
        self.artifacts == other.artifacts
            && self.manifest == other.manifest
            && self.monsters == other.monsters
            && self.items == other.items
            && self.roles == other.roles
            && self.races == other.races
            && self.mechanics == other.mechanics
    }
}

static VANILLA: OnceLock<Arc<Ruleset>> = OnceLock::new();

impl Ruleset {
    /// Return the singleton vanilla NetHack 3.6.1 ruleset.
    pub fn vanilla() -> Arc<Ruleset> {
        Arc::clone(VANILLA.get_or_init(|| Arc::new(build_vanilla_ruleset())))
    }

    /// Construct a Ruleset from its individual components, automatically building lookup indices.
    pub fn from_parts(
        manifest: PackManifest,
        monsters: Vec<MonsterDef>,
        items: Vec<ItemDef>,
        roles: Vec<RoleDef>,
        races: Vec<RaceDef>,
        mechanics: MechanicsSection,
    ) -> Self {
        let mut rs = Self {
            artifacts: crate::artifacts::vanilla_artifacts(),
            manifest,
            monsters,
            items,
            roles,
            races,
            mechanics,
            index: RulesetIndex::default(),
        };
        rs.reindex();
        rs
    }

    /// Rebuild all internal lookup indices after deserialization or modification.
    pub fn reindex(&mut self) {
        let mut idx = RulesetIndex::default();
        for (i, m) in self.monsters.iter().enumerate() {
            idx.monsters_by_name.insert(m.name.to_ascii_lowercase(), i);
            if let Some(id) = m.id {
                idx.monsters_by_id.insert(id, i);
            }
        }
        for (i, it) in self.items.iter().enumerate() {
            idx.items_by_name.insert(it.name.to_ascii_lowercase(), i);
            if let Some(id) = it.id {
                idx.items_by_id.insert(id, i);
            }
        }
        for (i, r) in self.roles.iter().enumerate() {
            idx.roles_by_id.insert(r.id, i);
        }
        for (i, rc) in self.races.iter().enumerate() {
            idx.races_by_id.insert(rc.id, i);
        }
        self.index = idx;
    }

    /// Look up a monster by name, stripping runtime decorations ("hostile ", "ghost of ").
    pub fn monster(&self, name: &str) -> Option<&MonsterDef> {
        let lower = name.to_ascii_lowercase();
        let base = if lower.starts_with("ghost of ") {
            "ghost"
        } else {
            lower.strip_prefix("hostile ").unwrap_or(&lower)
        };
        self.index
            .monsters_by_name
            .get(base)
            .and_then(|&i| self.monsters.get(i))
    }

    /// Resolve persisted identity first. An explicit missing identity never
    /// falls back to a mutable display name. Old saves retain decorated lookup.
    pub fn monster_for_actor(&self, actor: &ActorRecord) -> Option<&MonsterDef> {
        match &actor.species {
            Some(species) => self.monster_for_species(species),
            None => self.monster(&actor.name),
        }
    }

    /// Resolve an explicit owned species key without a display-name fallback.
    pub fn monster_for_species(&self, species: &ActorSpecies) -> Option<&MonsterDef> {
        match species {
            ActorSpecies::Vanilla(key) => self.monster_by_id(MonsterSpeciesId::from_c_name(key)?),
            ActorSpecies::Custom(key) => self
                .index
                .monsters_by_name
                .get(key)
                .and_then(|&i| self.monsters.get(i))
                .filter(|def| def.id.is_none()),
        }
    }

    /// Legacy absent role.mnum metadata uses only the canonical source role ID.
    pub fn original_monster_for_role(&self, id: RoleId) -> Option<&MonsterDef> {
        match &self.role(id)?.original_monster {
            Some(species) => self.monster_for_species(species),
            None => self.monster_by_id(original_role_monster(id)),
        }
    }

    /// Look up a monster by its canonical species ID.
    pub fn monster_by_id(&self, id: MonsterSpeciesId) -> Option<&MonsterDef> {
        self.index
            .monsters_by_id
            .get(&id)
            .and_then(|&i| self.monsters.get(i))
    }

    /// Look up an item by name (case-insensitive).
    pub fn item(&self, name: &str) -> Option<&ItemDef> {
        let lower = name.to_ascii_lowercase();
        self.index
            .items_by_name
            .get(&lower)
            .and_then(|&i| self.items.get(i))
    }

    /// Look up an item by its canonical item kind ID.
    pub fn item_by_id(&self, id: ItemKindId) -> Option<&ItemDef> {
        self.index
            .items_by_id
            .get(&id)
            .and_then(|&i| self.items.get(i))
    }

    /// Resolve persisted identity only within this owned ruleset.
    pub fn item_for_definition(&self, definition: &ItemDefinition) -> Option<&ItemDef> {
        match definition {
            ItemDefinition::Vanilla(symbol) => self.item_by_id(ItemKindId::from_c_name(symbol)?),
            ItemDefinition::Custom(key) => self
                .index
                .items_by_name
                .get(key)
                .and_then(|&i| self.items.get(i))
                .filter(|def| def.id.is_none()),
        }
    }

    /// Look up a player role by role ID.
    pub fn role(&self, id: RoleId) -> Option<&RoleDef> {
        self.index
            .roles_by_id
            .get(&id)
            .and_then(|&i| self.roles.get(i))
    }

    /// Look up a player race by race ID.
    pub fn race(&self, id: RaceId) -> Option<&RaceDef> {
        self.index
            .races_by_id
            .get(&id)
            .and_then(|&i| self.races.get(i))
    }

    /// Return the glyph/class character for a monster name.
    pub fn monster_class_of(&self, name: &str) -> Option<char> {
        self.monster(name).map(|m| m.glyph)
    }

    /// Spawn an ActorRecord from ruleset monster data.
    pub fn create_monster_record(
        &self,
        name: &str,
        coord: Coord,
        rng: &mut impl Rng,
    ) -> Option<ActorRecord> {
        let def = self.monster(name)?;
        Some(self.create_monster_record_from_def(def, coord, MonsterSpawnContext::default(), rng))
    }

    /// Spawn using explicit plane context and this ruleset's owned definition.
    pub fn create_monster_record_with_context(
        &self,
        name: &str,
        coord: Coord,
        context: MonsterSpawnContext,
        rng: &mut impl Rng,
    ) -> Option<ActorRecord> {
        Some(self.create_monster_record_from_def(self.monster(name)?, coord, context, rng))
    }

    pub fn create_monster_record_from_def(
        &self,
        def: &MonsterDef,
        coord: Coord,
        context: MonsterSpawnContext,
        rng: &mut impl Rng,
    ) -> ActorRecord {
        let mut actor = if def.sample_hp {
            let hp = compute_monster_hp(def, context, rng);
            let level = monster_spawn_level(def, hp);
            def.create_record_with_hp(coord, hp, hp, level)
        } else {
            def.create_record_with_hp(coord, def.base_hp, def.max_hp, def.level)
        };
        actor.sex = Some(def.sample_sex(rng));
        actor
    }

    /// Ordinary random-generation initialization, C makemon/newmonhp.
    /// Explicit factories retain their original RNG contract. Fixed pack HP
    /// retains its policy; sampled definitions use current difficulty/hero level.
    pub fn create_random_monster_record_from_def(
        &self,
        def: &MonsterDef,
        coord: Coord,
        context: MonsterSpawnContext,
        level_context: (u32, u32),
        rng: &mut impl Rng,
    ) -> ActorRecord {
        self.try_create_random_monster_record_from_def(def, coord, context, level_context, |draw| {
            Ok::<_, std::convert::Infallible>(draw.sample(rng))
        })
        .unwrap()
    }

    /// Fallible ordinary initialization. Successful earlier draws remain
    /// consumed on refusal; no partially initialized actor is returned.
    pub fn try_create_random_monster_record_from_def<E>(
        &self,
        def: &MonsterDef,
        coord: Coord,
        context: MonsterSpawnContext,
        level_context: (u32, u32),
        mut sample: impl FnMut(crate::monsters::MonsterDraw) -> Result<u32, E>,
    ) -> Result<ActorRecord, E> {
        let _identity_draw = sample(crate::monsters::MonsterDraw::Below(2))?;
        let mut actor = if def.sample_hp {
            let adjusted = if def.level > 49 {
                50
            } else {
                crate::monsters::ordinary_adjusted_level(
                    def.level,
                    level_context.0,
                    level_context.1,
                )
            };
            let hp = crate::monsters::try_compute_monster_hp_at_level(
                def,
                adjusted,
                context,
                &mut sample,
            )?;
            let level = crate::monsters::random_monster_spawn_level(def, hp, adjusted);
            def.create_record_with_hp(coord, hp, hp, level)
        } else {
            def.create_record_with_hp(coord, def.base_hp, def.max_hp, def.level)
        };
        actor.sex = Some(def.try_sample_sex(&mut sample)?);
        Ok(actor)
    }

    /// Detached ordinary revival initialization. Consume C's nonwrapping
    /// next_ident draw before HP, even though arena keys are a different owner.
    /// Saved-traits callers pass no forced sex and restore their payload later.
    pub fn create_revival_record_from_def(
        &self,
        def: &MonsterDef,
        coord: Coord,
        context: MonsterSpawnContext,
        level_context: (u32, u32),
        forced_sex: Option<ActorSex>,
        rng: &mut impl Rng,
    ) -> ActorRecord {
        let _identity_draw = rng.random_range(0..2u32);
        let mut adjusted = def.clone();
        adjusted.level =
            crate::monsters::ordinary_adjusted_level(def.level, level_context.0, level_context.1);
        let hp = compute_monster_hp(&adjusted, context, rng);
        let mut actor = def.create_record_with_hp(coord, hp, hp, adjusted.level);
        actor.sex = Some(
            def.fixed_sex()
                .or(forced_sex)
                .unwrap_or_else(|| def.sample_sex(rng)),
        );
        actor
    }

    /// Spawn an ActorRecord by its canonical species ID.
    pub fn create_monster_record_by_id(
        &self,
        id: MonsterSpeciesId,
        coord: Coord,
        rng: &mut impl Rng,
    ) -> Option<ActorRecord> {
        let def = self.monster_by_id(id)?;
        Some(self.create_monster_record_from_def(def, coord, MonsterSpawnContext::default(), rng))
    }

    pub fn create_monster_record_by_id_with_context(
        &self,
        id: MonsterSpeciesId,
        coord: Coord,
        context: MonsterSpawnContext,
        rng: &mut impl Rng,
    ) -> Option<ActorRecord> {
        Some(self.create_monster_record_from_def(self.monster_by_id(id)?, coord, context, rng))
    }

    /// Spawn an ItemRecord from ruleset item data.
    pub fn create_item_record(
        &self,
        name: &str,
        location: ItemLocation,
        buc: Buc,
    ) -> Option<ItemRecord> {
        let def = self.item(name)?;
        let charges = if def.class != ItemClass::Wand {
            0
        } else if def.id == Some(ItemKindId::WAN_WISHING) {
            1
        } else {
            match def.wand_dir {
                Some(WandDir::NoDir) => 13,
                _ => 6,
            }
        };
        Some(ItemRecord {
            definition: Some(match def.id {
                Some(id) => ItemDefinition::Vanilla(id.c_name().to_owned()),
                None => ItemDefinition::Custom(def.name.to_ascii_lowercase()),
            }),
            saved_monster_traits: None,
            artifact_id: self.artifact_id_for_item(&def.name).map(str::to_owned),
            name: def.name.clone(),
            class: def.class,
            weight: def.weight,
            buc,
            is_container: def.is_container,
            is_bag_of_holding: def.is_bag_of_holding,
            enchantment: charges,
            erosion: 0,
            proofed: false,
            location,
            corpse_no_revive: false,
            corpse_species: (def.id == Some(ItemKindId::CORPSE))
                .then_some(nethacked_arena::CorpseSpecies::Unspecified),
            is_ice_box: matches!(
                def.initialization,
                crate::item_init::ItemInitProfile::Container {
                    container: crate::item_init::ContainerInit::IceBox
                }
            ),
            corpse_race: None,
            corpse_age: 0,
            rot_threshold: 50,
            recharged: 0,
            quantity: 1,
            poisoned: false,
            locked: false,
            trapped: false,
            trap_known: false,
        })
    }

    /// Spawn an ItemRecord by its canonical item kind ID.
    pub fn create_item_record_by_id(
        &self,
        id: ItemKindId,
        location: ItemLocation,
        buc: Buc,
    ) -> Option<ItemRecord> {
        let def = self.item_by_id(id)?;
        self.create_item_record(&def.name, location, buc)
    }

    /// Spawn the player actor into the entity arena. Her starting inventory is
    /// C's kit ([`role_kit`](crate::role_kit)), which the simulation gives her
    /// (C `ini_inv`).
    pub fn spawn_player_character(
        &self,
        cfg: &CharacterConfig,
        coord: Coord,
        arena: &mut EntityArena,
    ) -> ActorId {
        let role = self.role(cfg.role).expect("Role must exist in ruleset");
        self.race(cfg.race).expect("Race must exist in ruleset");

        let actor = ActorRecord {
            sex: Some(match cfg.gender {
                crate::roles::Gender::Male => ActorSex::Male,
                crate::roles::Gender::Female => ActorSex::Female,
            }),
            species: None,
            name: cfg.name.clone(),
            coord,
            hp: role.base_hp,
            max_hp: role.base_hp,
            ac: role.ac,
            level: 1,
            speed: role.speed,
            movement: 0,
            alignment: cfg.alignment,
            // The hero's properties are the sim's HeroProps (C u.uprops); a
            // race's arrive through adjabil (C u_init.c:999).
            intrinsics: Intrinsics::empty(),
            is_player: true,
            is_unique: true,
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
}

/// The fixed entries of C's kit for `role` ([`role_kit`](crate::role_kit)), with
/// their `trspe` (`None` for C's `UNDEF_SPE`): a pack's view of the kit. The
/// game gives C's kit itself (the simulation's `ini_inv`).
fn vanilla_starting_items(role: RoleId) -> Vec<StartingItem> {
    crate::role_kit(role)
        .iter()
        .filter_map(|entry| {
            let kind = entry.trotyp?;
            Some(StartingItem {
                item: get_item_archetype(kind).name.to_string(),
                spe: (entry.trspe != crate::KitItem::UNDEF_SPE).then_some(entry.trspe),
            })
        })
        .collect()
}

fn build_vanilla_ruleset() -> Ruleset {
    let manifest = PackManifest {
        id: "vanilla".to_string(),
        name: "Vanilla NetHack 3.6.1".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        base: "".to_string(),
        description: "Vanilla NetHack 3.6.1 ruleset".to_string(),
    };

    let monsters: Vec<MonsterDef> = BESTIARY
        .iter()
        .map(|arch| MonsterDef {
            id: Some(arch.id),
            name: arch.name.to_string(),
            glyph: arch.glyph,
            corpse_timeout_policy: arch.corpse_timeout_policy,
            corpse_thaw_policy: arch.corpse_thaw_policy,
            base_hp: arch.base_hp,
            max_hp: arch.max_hp,
            sample_hp: true,
            ac: arch.ac,
            level: arch.level,
            speed: arch.speed,
            alignment: arch.alignment,
            intrinsics: arch.intrinsics,
            attacks: arch.attacks.to_vec(),
            size: arch.size,
            body_weight: arch.body_weight,
            corpse_nutrition: arch.corpse_nutrition,
            peaceful_by_default: arch.peaceful_by_default,
            always_hostile: arch.always_hostile,
            maligntyp: arch.maligntyp,
            msound: arch.msound,
            m2_race: arch.m2_race,
            is_human: arch.is_human,
            is_unique: arch.is_unique,
            mindless: arch.mindless,
            ai_behavior: arch.ai_behavior,
            abilities: arch.abilities.to_vec(),
            difficulty: arch.difficulty,
            frequency: arch.frequency,
            gen_flags: arch.gen_flags.iter().map(|s| s.to_string()).collect(),
            flags: arch.flags.iter().map(|s| s.to_string()).collect(),
        })
        .collect();

    let items: Vec<ItemDef> = ITEM_CATALOG
        .iter()
        .map(|arch| {
            let armor = arch.armor_slot.map(|slot| ArmorDef {
                slot,
                base_ac: arch.ac_bonus,
                magic_cancellation: arch.magic_cancellation,
            });
            ItemDef {
                unique: arch.unique,
                id: Some(arch.id),
                name: arch.name.to_string(),
                class: arch.class,
                weight: arch.weight,
                cost: arch.cost,
                damage_small: arch.damage_small,
                damage_large: arch.damage_large,
                ac_bonus: arch.ac_bonus,
                is_container: arch.is_container,
                is_bag_of_holding: arch.is_bag_of_holding,
                oc_magic: arch.oc_magic,
                wand_dir: arch.wand_dir,
                nutrition: arch.nutrition,
                oc_delay: arch.oc_delay,
                oprop: arch.oprop,
                armor,
                initialization: arch.initialization,
                generation_weight: arch.prob,
                generation_weight_missing: false,
            }
        })
        .collect();

    let roles: Vec<RoleDef> = ROLES
        .iter()
        .map(|role| {
            let starting_items = vanilla_starting_items(role.id);
            let skills = starting_skills(role.id);
            let pantheon = get_pantheon_for_role(role.id);
            let quest = get_role_quest_config(role.name).map(|q| QuestDef {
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
                    original_role_monster(role.id).c_name().to_owned(),
                )),
                name: role.name.to_string(),
                base_hp: role.base_hp,
                ac: role.ac,
                speed: role.speed,
                default_alignment: role.default_alignment,
                starting_items,
                skills,
                pantheon: [
                    pantheon.lawful.name,
                    pantheon.neutral.name,
                    pantheon.chaotic.name,
                ],
                quest,
                initial_alignment_record: role.initial_alignment_record,
            }
        })
        .collect();

    let races: Vec<RaceDef> = RACES
        .iter()
        .map(|race| RaceDef {
            id: race.id,
            name: race.name.to_string(),
            intrinsics: race.intrinsics,
        })
        .collect();

    Ruleset::from_parts(
        manifest,
        monsters,
        items,
        roles,
        races,
        MechanicsSection::default(),
    )
}

/// Canonical list of monsters required by core simulation mechanics.
pub const ENGINE_REQUIRED_MONSTERS: &[&str] = &[
    "shopkeeper",
    "ghost",
    "djinni",
    "little dog",
    "kitten",
    "Norn",
    "Neferet the Green",
    "Pelias",
    "King Arthur",
    "Grand Master",
    "Master Assassin",
    "Hippocrates",
    "Twoflower",
    "Lord Carnarvon",
    "Lord Surtur",
    "Dark One",
    "Thoth Amon",
    "Ixoth",
    "Master Kaen",
    "Master of Thieves",
    "Cyclops",
    "Minion of Huhetotl",
    "student",
    "chieftain",
    "attendant",
    "page",
    "abbot",
    "thug",
    "guide",
    "warrior",
    "apprentice",
    "Wizard of Yendor",
    "Vlad the Impaler",
    "Croesus",
    "Medusa",
    "master lich",
];

/// Canonical list of items required by core simulation mechanics.
pub const ENGINE_REQUIRED_ITEMS: &[&str] = &[
    "Amulet of Yendor",
    "Bell of Opening",
    "Candelabrum of Invocation",
    "Book of the Dead",
    "boulder",
    "gold piece",
    "luckstone",
    "The Orb of Fate",
    "The Eye of the Aethiopica",
    "The Heart of Ahriman",
    "The Magic Mirror of Merlin",
    "The Eyes of the Overworld",
    "The Master Key of Thievery",
    "The Tsurugi of Muramasa",
    "The Platinum Yendorian Express Card",
    "The Staff of Aesculapius",
    "The Orb of Detection",
];

/// Released role.c mnum, u_init.c:991; these are canonical identifiers.
fn original_role_monster(role: RoleId) -> MonsterSpeciesId {
    use MonsterSpeciesId as M;
    match role {
        RoleId::Archaeologist => M::ARCHEOLOGIST,
        RoleId::Barbarian => M::BARBARIAN,
        RoleId::Healer => M::HEALER,
        RoleId::Knight => M::KNIGHT,
        RoleId::Monk => M::MONK,
        RoleId::Rogue => M::ROGUE,
        RoleId::Tourist => M::TOURIST,
        RoleId::Valkyrie => M::VALKYRIE,
        RoleId::Wizard => M::WIZARD,
    }
}

// ActorSpecies belongs to arena, which has no schema feature. Preserve its exact
// externally tagged wire shape without changing that runtime owner.
#[cfg(feature = "schema")]
#[derive(schemars::JsonSchema)]
#[allow(dead_code)]
enum OriginalMonsterSchema {
    Vanilla(String),
    Custom(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_role_def_serde_default_initial_alignment_record() {
        let json_without_field = r#"{
            "id": "Barbarian",
            "name": "Barbarian",
            "base_hp": 20,
            "ac": 10,
            "speed": 12,
            "default_alignment": "Chaotic",
            "starting_items": [],
            "skills": [],
            "pantheon": ["Mitra", "Crom", "Set"],
            "quest": null
        }"#;

        let role_def: RoleDef =
            serde_json::from_str(json_without_field).expect("deserialization should succeed");
        assert_eq!(
            role_def.initial_alignment_record, 10,
            "omitted initial_alignment_record must default to 10"
        );
    }

    #[test]
    fn test_vanilla_roles_canonical_initrecord_values() {
        let ruleset = Ruleset::vanilla();
        for role in &ruleset.roles {
            let expected = match role.id {
                RoleId::Valkyrie | RoleId::Wizard | RoleId::Tourist => 0,
                RoleId::Barbarian
                | RoleId::Rogue
                | RoleId::Knight
                | RoleId::Monk
                | RoleId::Healer
                | RoleId::Archaeologist => 10,
            };
            assert_eq!(
                role.initial_alignment_record, expected,
                "role {:?} initial_alignment_record should match NetHack C urole.initrecord",
                role.id
            );
        }
    }
}

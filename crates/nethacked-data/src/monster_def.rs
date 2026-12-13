//! Owned definition of a monster species (`MonsterDef`), and the C bits it carries.

use nethacked_arena::{ActorRecord, ActorSex, ActorSpecies};
use nethacked_types::{Alignment, Attack, Coord, Intrinsics, MResist, MonsterAbility};
use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::monsters::{
    AiBehavior, CorpseThawPolicy, CorpseTimeoutPolicy, MonsterArchetype, MonsterSize, MonsterSound,
    MonsterSpeciesId,
};
use crate::roles::RaceId;

/// One of C's `mflags1..3` words: derived from the text flags, so never stored and not part of a
/// definition's hash (`MonsterDef::sync_flag_words` is the one place that sets it). Two words are
/// equal when their bits are: a definition whose words went stale is not equal to a fresh one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FlagWord(pub u32);

impl std::ops::BitAnd<u32> for FlagWord {
    type Output = u32;

    fn bitand(self, mask: u32) -> u32 {
        self.0 & mask
    }
}

fn is_zero_weight(value: &u32) -> bool {
    *value == 0
}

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
    /// C `M1_*`/`M2_*`/`M3_*` flags, lowercase without prefix (`fly`, `nasty`, ...). The text form
    /// of packs; `flags1..3` hold the same bits as C's words, and [`Self::set_flags`] keeps both.
    #[serde(default)]
    pub flags: Vec<String>,
    /// C `mr`: magic resistance in percent (`LVL()`'s 4th value).
    #[serde(default, skip_serializing_if = "is_zero_mr")]
    pub mr: u8,
    /// C `mresists` (`MR_*`).
    #[serde(default, skip_serializing_if = "is_no_resist")]
    pub resists: MResist,
    /// C `mconveys` (`MR_*`): what eating the corpse may give.
    #[serde(default, skip_serializing_if = "is_no_resist")]
    pub conveys: MResist,
    /// C `mcolor` (`CLR_*` index); a definition without one has `NO_COLOR`.
    #[serde(default = "default_color", skip_serializing_if = "is_default_color")]
    pub color: u8,
    /// C `mflags1` (`M1_*`): derived from `flags` by [`Self::sync_flag_words`], never stored.
    #[serde(skip)]
    #[cfg_attr(feature = "schema", schemars(skip))]
    pub flags1: FlagWord,
    /// C `mflags2` (`M2_*`): derived from `flags` by [`Self::sync_flag_words`], never stored.
    #[serde(skip)]
    #[cfg_attr(feature = "schema", schemars(skip))]
    pub flags2: FlagWord,
    /// C `mflags3` (`M3_*`): derived from `flags` by [`Self::sync_flag_words`], never stored.
    #[serde(skip)]
    #[cfg_attr(feature = "schema", schemars(skip))]
    pub flags3: FlagWord,
}

fn is_zero_mr(value: &u8) -> bool {
    *value == 0
}

fn is_no_resist(value: &MResist) -> bool {
    value.0 == 0
}

fn default_color() -> u8 {
    crate::NO_COLOR
}

fn is_default_color(value: &u8) -> bool {
    *value == crate::NO_COLOR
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
            mon: Default::default(),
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

    /// Set the text flags and, from them, C's words `mflags1..3`.
    pub fn set_flags(&mut self, flags: Vec<String>) {
        self.flags = flags;
        self.sync_flag_words();
    }

    /// The one place that turns the text flags into C's words `mflags1..3`. The words are not
    /// serialized: the builder of the vanilla rules, the pack merge and `Ruleset::reindex` (after
    /// a load) call it, so they never go stale.
    pub fn sync_flag_words(&mut self) {
        let [f1, f2, f3] = crate::mflags::flag_words(&self.flags);
        (self.flags1, self.flags2, self.flags3) = (FlagWord(f1), FlagWord(f2), FlagWord(f3));
    }
}

impl MonsterDef {
    /// C `is_undead(ptr)`: `M2_UNDEAD`.
    // C: mondata.h is_undead
    pub fn is_undead(&self) -> bool {
        self.has_flag("undead")
    }

    /// C `is_demon(ptr)`: `M2_DEMON`.
    // C: mondata.h is_demon
    pub fn is_demon(&self) -> bool {
        self.has_flag("demon")
    }

    /// What holy damage hurts (weapon.c `dmgval`).
    pub fn is_demon_or_undead(&self) -> bool {
        self.is_demon() || self.is_undead()
    }

    /// Returns whether this monster is a temple priest or priest archetype.
    pub fn is_priest(&self) -> bool {
        self.name.to_lowercase().contains("priest")
    }
}

impl From<&MonsterArchetype> for MonsterDef {
    /// The definition of a vanilla species: C's `mons[]` row, with the bits of `SPECIES_BITS`.
    fn from(arch: &MonsterArchetype) -> Self {
        let bits = &crate::mflags::SPECIES_BITS[arch.id.index()];
        let mut def = MonsterDef {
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
            mr: bits.mr,
            resists: bits.resists,
            conveys: bits.conveys,
            color: crate::monster_color(arch.id),
            flags1: FlagWord::default(),
            flags2: FlagWord::default(),
            flags3: FlagWord::default(),
        };
        def.sync_flag_words();
        def
    }
}

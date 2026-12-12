//! Declarative item catalog and archetype registry for NetHackED.

use nethacked_arena::{ItemLocation, ItemRecord};
use nethacked_core::ac::ArmorSlot;
use nethacked_types::{ItemClass, Skill};
use serde::{Deserialize, Serialize};

use crate::props::Prop;

/// Wand direction class (C `oc_dir`, `include/objects.h:1445-1500`): `NODIR` wands
/// need no aim, `IMMEDIATE` wands affect the first target hit, `RAY` wands fire a beam.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum WandDir {
    NoDir,
    Immediate,
    Ray,
}

/// C `enum obj_material_types` (objclass.h:12-35), with C's values, so
/// objclass.h's ordered tests (`is_organic`, `is_metallic`) read as in C.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Material {
    NoMaterial = 0,
    Liquid = 1,
    Wax = 2,
    Veggy = 3,
    Flesh = 4,
    Paper = 5,
    Cloth = 6,
    Leather = 7,
    Wood = 8,
    Bone = 9,
    DragonHide = 10,
    Iron = 11,
    Metal = 12,
    Copper = 13,
    Silver = 14,
    Gold = 15,
    Platinum = 16,
    Mithril = 17,
    Plastic = 18,
    Glass = 19,
    Gemstone = 20,
    Mineral = 21,
}

/// Declarative specification of an item archetype (values from C `include/objects.h`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemArchetype {
    pub id: ItemKindId,
    pub name: &'static str,
    pub class: ItemClass,
    pub weight: u32,
    pub cost: u32,
    pub damage_small: (u32, u32),
    pub damage_large: (u32, u32),
    pub ac_bonus: i32,
    pub is_container: bool,
    pub is_bag_of_holding: bool,
    /// C `oc_magic` (`objects.h`), the item is magical.
    #[serde(default)]
    pub oc_magic: bool,
    /// C `oc_dir` for wands; `None` for every other class.
    #[serde(default)]
    pub wand_dir: Option<WandDir>,
    /// C `oc_nutrition` (food; wands carry 30 as in `objects.h:1448`). Corpses use 0 here:
    /// C takes corpse nutrition from the monster.
    #[serde(default)]
    pub nutrition: u32,
    /// Generation weight within the class (C `oc_prob`); 0 for artifacts.
    pub prob: u32,
    /// C `oc_delay`: class-specific use delay (including dressing armor).
    #[serde(default)]
    pub oc_delay: u32,
    /// C `oc_oprop`: the property the object gives when worn or wielded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oprop: Option<Prop>,
    /// C material (`objclass.h` `obj_material_types`), lowercase.
    pub material: &'static str,
    /// C `a_can` (armor `oc2`): magic cancellation 0..=3; 0 for non-armor.
    pub magic_cancellation: u32,
    /// Armor category (C `oc_armcat`); `None` for non-armor.
    pub armor_slot: Option<ArmorSlot>,
    /// An `artilist[]` artifact (properties of its base object, its own cost).
    pub artifact: bool,
    pub unique: bool,
    /// Generated supported-field profile from C class, flags and special kinds.
    #[serde(default)]
    pub initialization: crate::item_init::ItemInitProfile,
}

include!("generated/items.rs");

impl crate::ruleset::ItemDef {
    /// C `bimanual(otmp)` (obj.h): a weapon or tool whose `oc_bimanual` is
    /// set. A pack item without a C kind is one-handed.
    pub fn bimanual(&self) -> bool {
        matches!(self.class, ItemClass::Weapon | ItemClass::Tool)
            && self.id.is_some_and(|id| ITEM_BIG[id.index()])
    }

    /// C `objects[].oc_hitbon` (objclass.h:100, `oc_oc1`): a weapon's to-hit
    /// bonus (weapon.c:159). The same field is `a_ac` for armor. A pack item
    /// without a C kind has 0.
    pub fn hitbon(&self) -> i8 {
        self.id.map_or(0, |id| ITEM_OC1[id.index()])
    }

    /// C `objects[].oc_material` (objclass.h:82). A pack item without a C
    /// kind has `NoMaterial`.
    pub fn material(&self) -> Material {
        self.id
            .map_or(Material::NoMaterial, |id| ITEM_MATERIALS[id.index()])
    }
}
/// Look up an item archetype from the catalog table.
pub fn get_item_archetype(id: ItemKindId) -> &'static ItemArchetype {
    &ITEM_CATALOG[id.index()]
}

/// C `objects[].oc_skill` of `id`: the `P_*` name and whether C negates it.
pub fn item_skill(id: ItemKindId) -> Option<(&'static str, bool)> {
    ITEM_SKILLS[id.index()]
}

/// C `objects[].oc_skill` of `id` as a [`Skill`], and whether C negates it
/// (ammunition and missiles); `None` is C's `P_NONE`.
pub fn item_skill_id(id: ItemKindId) -> Option<(Skill, bool)> {
    ITEM_SKILL_IDS[id.index()]
}

/// C `OBJ_DESCR(objects[id])`, the unidentified look, as objects.h gives it
/// (o_init's shuffle of the random looks is not modelled, M4).
pub fn item_descr(id: ItemKindId) -> Option<&'static str> {
    ITEM_DESCRS[id.index()]
}

/// Look up a static archetype by its catalog name.
pub fn item_archetype_by_name(name: &str) -> Option<&'static ItemArchetype> {
    ITEM_CATALOG
        .iter()
        .find(|item| item.name.eq_ignore_ascii_case(name))
}

use nethacked_types::Buc;

/// Initial charges for a freshly generated wand (stored in `enchantment`).
pub fn initial_wand_charges(id: ItemKindId) -> i8 {
    let arch = get_item_archetype(id);
    if arch.class != nethacked_types::ItemClass::Wand {
        return 0;
    }
    // C mkobj.c:1115-1124: wishing spe=1; NODIR rn1(5,11)=11..15; directional rn1(5,4)=4..8.
    // The catalog has no RNG, so the fixed mid-range values 13 / 6 stand in (spec divergence).
    match (id, arch.wand_dir) {
        (ItemKindId::WAN_WISHING, _) => 1,
        (_, Some(WandDir::NoDir)) => 13,
        _ => 6,
    }
}

/// Factory function to spawn an ItemRecord from declarative archetype data.
pub fn create_item_record(id: ItemKindId, location: ItemLocation, buc: Buc) -> ItemRecord {
    let arch = get_item_archetype(id);
    ItemRecord {
        definition: Some(nethacked_types::ItemDefinition::Vanilla(
            id.c_name().to_owned(),
        )),
        saved_monster_traits: None,
        artifact_id: crate::artifacts::canonical_artifact_id(id).map(str::to_owned),
        name: arch.name.to_string(),
        class: arch.class,
        weight: arch.weight,
        buc,
        is_container: arch.is_container,
        is_bag_of_holding: arch.is_bag_of_holding,
        enchantment: initial_wand_charges(id),
        erosion: 0,
        proofed: false,
        location,
        corpse_no_revive: false,
        corpse_species: (id == ItemKindId::CORPSE)
            .then_some(nethacked_arena::CorpseSpecies::Unspecified),
        is_ice_box: id == ItemKindId::ICE_BOX,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
    }
}

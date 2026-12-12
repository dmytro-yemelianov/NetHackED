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
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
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
}

include!("generated/items.rs");

/// C's `objects[]` index minus 18 (0 to 462, the order of `objects.toml`): C's
/// slots 0 to 17 are the strange object and the 17 generic class objects
/// (objects.h:86-108), `FIRST_OBJECT` is 18 (ARROW). So `ObjIdx(9)` is the spear,
/// C's otyp 27: use [`ObjIdx::c_otyp`] and [`ObjIdx::from_c_otyp`] for C's number
/// (the O4 traces print it). It is not an [`ItemKindId`]: that skips the 23
/// unnamed objects (the scroll labels and the wand looks) that C still shuffles
/// (`obj_shuffle_range`, o_init.c:293).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ObjIdx(pub u16);

impl ObjIdx {
    /// Number of C objects.
    pub const COUNT: usize = 463;

    /// C's `FIRST_OBJECT` (objects.h:108): the strange object and the 17 generic
    /// class objects fill C's slots 0 to 17, so ARROW is 18.
    pub const C_FIRST: u16 = 18;

    /// Row index in the generated `objects[]` table (C's index minus 18).
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// C's `otyp` of this object (`objects[]` index; the spear is 27).
    pub const fn c_otyp(self) -> u16 {
        self.0 + Self::C_FIRST
    }

    /// The object of C's `otyp`; `None` for the strange and the generic objects
    /// (0 to 17) and past the last object (480).
    pub const fn from_c_otyp(otyp: u16) -> Option<Self> {
        if otyp >= Self::C_FIRST && ((otyp - Self::C_FIRST) as usize) < Self::COUNT {
            Some(Self(otyp - Self::C_FIRST))
        } else {
            None
        }
    }

    /// Every C object index, in order.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..Self::COUNT as u16).map(Self)
    }

    /// The item kind of this object; `None` for one of the 23 unnamed objects.
    pub fn kind(self) -> Option<ItemKindId> {
        ItemKindId::all().find(|k| k.obj_index() == self)
    }
}

impl ItemKindId {
    /// C's `objects[]` index of this kind; an `ART_*` kind has its base object's.
    pub fn obj_index(self) -> ObjIdx {
        ITEM_OBJ_INDEX[self.index()]
    }
}

/// One C `objects[]` row before o_init (objclass.h `struct objclass`): the
/// fields the identification code reads. A generated constant; the per-game
/// copy that o_init shuffles is the world's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjClass {
    /// `oc_class`.
    pub class: ItemClass,
    /// `OBJ_DESCR`, the unidentified look; `None` when C has none.
    pub descr: Option<&'static str>,
    /// `oc_name_known` as objects.h sets it (C's `nmkn` bit): true exactly when there is no description.
    pub name_known: bool,
    /// `oc_merge`.
    pub merge: bool,
    /// `oc_uses_known`.
    pub uses_known: bool,
    /// `oc_charged`.
    pub charged: bool,
    /// `oc_nowish`.
    pub nowish: bool,
    /// `oc_tough`.
    pub tough: bool,
    /// `oc_unique`.
    pub unique: bool,
    /// `oc_magic`.
    pub magic: bool,
    /// `oc_color`, a C colour index (`include/color.h`).
    pub color: u8,
    /// `oc_material`.
    pub material: Material,
    /// `oc_prob`.
    pub prob: i16,
    /// `oc_dir`: NODIR 1, IMMEDIATE 2, RAY 3 for wands and spells; PIERCE 1, SLASH 2, WHACK 4 for weapons.
    pub dir: u8,
    /// `oc_level` (`oc_oc2`) of a spellbook; 0 for every other class.
    pub level: i8,
}

/// The C object at `idx`.
pub fn objclass(idx: ObjIdx) -> &'static ObjClass {
    &OBJCLASSES[idx.index()]
}

/// The C object of an item kind (an artifact: its base object).
pub fn objclass_of(kind: ItemKindId) -> &'static ObjClass {
    objclass(kind.obj_index())
}

include!("generated/objclass.rs");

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

/// C `OBJ_DESCR(objects[id])`, the unidentified look, as objects.h gives it.
/// The look in a game, after o_init's shuffle, is the engine's `oc_descr`.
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
        link: 0,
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
        obj: Default::default(),
    }
}

/// Die size `k` of C's `wand_explode` damage `d(n, k)` for a wand kind (read.c:2426-2455):
/// wishing 12; cancellation, death, polymorph, undead turning 10; cold, fire, lightning,
/// magic missile 8; nothing 4; every other kind, and a wand with no C kind, 6.
// C: read.c wand_explode
pub fn wand_explode_die_size(kind: Option<ItemKindId>) -> u32 {
    use ItemKindId as K;
    match kind {
        Some(K::WAN_WISHING) => 12,
        Some(K::WAN_CANCELLATION | K::WAN_DEATH | K::WAN_POLYMORPH | K::WAN_UNDEAD_TURNING) => 10,
        Some(K::WAN_COLD | K::WAN_FIRE | K::WAN_LIGHTNING | K::WAN_MAGIC_MISSILE) => 8,
        Some(K::WAN_NOTHING) => 4,
        _ => 6,
    }
}

/// What dipping a potion into another makes in the engine: healing with speed is extra healing
/// (the one case of C's `mixtype`, potion.c, that the engine has), and anything with water is
/// water. The order does not matter. `None` for a pair that makes nothing, and for a kind that has
/// no C id.
// C: potion.c mixtype (POT_HEALING with POT_SPEED)
pub fn mix_alchemy(a: Option<ItemKindId>, b: Option<ItemKindId>) -> Option<ItemKindId> {
    use ItemKindId as K;
    match (a?, b?) {
        (K::POT_HEALING, K::POT_SPEED) | (K::POT_SPEED, K::POT_HEALING) => {
            Some(K::POT_EXTRA_HEALING)
        }
        (K::POT_WATER, _) | (_, K::POT_WATER) => Some(K::POT_WATER),
        _ => None,
    }
}

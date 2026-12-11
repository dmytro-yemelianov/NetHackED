//! M3's generated C tables: properties (include/prop.h, timeout.c
//! `propertynames[]`), skills (include/skills.h, u_init.c `Skill_*[]`) and
//! starting kits (u_init.c).
use nethacked_data::{
    c_role_kits, get_item_archetype, race_kit_substitute, role_kit, role_skill_max,
    ItemKindId as K, KitItem, Prop, RaceId, RoleId, Ruleset, Skill, SkillLevel, WornMask,
    ITEM_CATALOG,
};

#[test]
fn prop_ids_are_cs() {
    // include/prop.h:15-91 enum prop_types.
    assert_eq!(Prop::FireRes as u8, 1);
    assert_eq!(Prop::Antimagic as u8, 12);
    assert_eq!(Prop::Levitation as u8, 48);
    assert_eq!(Prop::Regeneration as u8, 57);
    assert_eq!(Prop::Reflecting as u8, 65);
    assert_eq!(Prop::FreeAction as u8, 66);
    assert_eq!(Prop::Lifesaved as u8, 68);
    assert_eq!(*Prop::ALL.last().unwrap(), Prop::Lifesaved); // LAST_PROP
    assert_eq!(Prop::ALL.len(), 68);
    assert_eq!(Prop::from_c(19), Some(Prop::Strangled));
    // include/prop.h:101-121 W_* masks.
    assert_eq!(WornMask::W_ARMOR.bits(), 0x7f);
    assert_eq!(WornMask::W_RING, WornMask::W_RINGL | WornMask::W_RINGR);
    assert!(WornMask::W_ACCESSORY.contains(WornMask::W_TOOL));
}

#[test]
fn prop_names_are_cs() {
    // src/timeout.c propertynames[].
    assert_eq!(Prop::Antimagic.name(), "magic resistance");
    assert_eq!(Prop::Regeneration.name(), "HP regeneration");
}

#[test]
fn every_oc_oprop_maps() {
    // data/nethack-5.0/objects.toml `property` is C's oc_oprop.
    let toml = include_str!("../../../data/nethack-5.0/objects.toml");
    let mut expected = Vec::new();
    for block in toml.split("[[object]]").skip(1) {
        let field = |key: &str| {
            block
                .lines()
                .find_map(|l| l.strip_prefix(key))
                .map(|v| v.trim_matches('"').to_string())
        };
        if let (Some(id), Some(prop)) = (field("id = "), field("property = ")) {
            expected.push((id, prop));
        }
    }
    assert_eq!(expected.len(), 80);
    let rules = Ruleset::vanilla();
    for (id, prop) in &expected {
        let item = ITEM_CATALOG
            .iter()
            .find(|a| a.id.c_name() == id.as_str())
            .unwrap_or_else(|| panic!("{id} in the catalog"));
        let oprop = item.oprop.unwrap_or_else(|| panic!("{id} has oprop"));
        assert_eq!(oprop.c_name_lower(), *prop, "{id}");
        assert_eq!(
            rules.item_by_id(item.id).unwrap().oprop,
            Some(oprop),
            "{id}"
        );
    }
    let base = ITEM_CATALOG.iter().filter(|a| !a.artifact);
    assert_eq!(base.filter(|a| a.oprop.is_some()).count(), 80);
    assert_eq!(
        get_item_archetype(K::RIN_REGENERATION).oprop,
        Some(Prop::Regeneration)
    );
    assert_eq!(
        get_item_archetype(K::CLOAK_OF_MAGIC_RESISTANCE).oprop,
        Some(Prop::Antimagic)
    );
}

/// C's lower-case enum name, as `objects.toml` spells `oc_oprop`.
trait CName {
    fn c_name_lower(self) -> String;
}

impl CName for Prop {
    fn c_name_lower(self) -> String {
        let json = serde_json::to_value(self).unwrap();
        let name = json.as_str().unwrap();
        name.strip_suffix("_resistance")
            .map_or(name.to_string(), |p| format!("{p}_res"))
    }
}

#[test]
fn skills_are_cs() {
    // include/skills.h:24-64 enum p_skills.
    assert_eq!(Skill::Dagger as u8, 1);
    assert_eq!(Skill::Bow as u8, 20);
    assert_eq!(Skill::UnicornHorn as u8, 27);
    assert_eq!(Skill::BareHanded as u8, 35);
    assert_eq!(Skill::Riding as u8, 37);
    assert_eq!(Skill::MARTIAL_ARTS, Skill::BareHanded);
    assert_eq!(SkillLevel::Restricted as u8, 0);
    assert_eq!(SkillLevel::GrandMaster as u8, 6);
    // src/weapon.c P_NAME.
    assert_eq!(Skill::BroadSword.name(false), "broadsword");
    assert_eq!(Skill::BareHanded.name(true), "martial arts");
}

#[test]
fn archeologist_skills() {
    // src/u_init.c:257 Skill_A.
    let a = RoleId::Archaeologist;
    assert_eq!(role_skill_max(a, Skill::PickAxe), SkillLevel::Expert);
    assert_eq!(role_skill_max(a, Skill::Dagger), SkillLevel::Basic);
    assert_eq!(role_skill_max(a, Skill::Sling), SkillLevel::Skilled);
    assert_eq!(role_skill_max(a, Skill::BareHanded), SkillLevel::Expert);
    assert_eq!(role_skill_max(a, Skill::LongSword), SkillLevel::Restricted);
    // src/u_init.c:375 Skill_Mon lists P_MARTIAL_ARTS.
    assert_eq!(
        role_skill_max(RoleId::Monk, Skill::BareHanded),
        SkillLevel::GrandMaster
    );
}

fn kit(otyp: K, spe: i8, quan: (u8, u8)) -> (Option<K>, i8, u8, u8) {
    (Some(otyp), spe, quan.0, quan.1)
}

fn fields(k: &KitItem) -> (Option<K>, i8, u8, u8) {
    (k.trotyp, k.trspe, k.trquan_min, k.trquan_max)
}

#[test]
fn valkyrie_role_kit_table_is_cs() {
    // src/u_init.c:160-165 Valkyrie[].
    let v: Vec<_> = role_kit(RoleId::Valkyrie).iter().map(fields).collect();
    assert_eq!(
        v,
        [
            kit(K::SPEAR, 1, (1, 1)),
            kit(K::DAGGER, 0, (1, 1)),
            kit(K::SMALL_SHIELD, 3, (1, 1)),
            kit(K::FOOD_RATION, 0, (1, 1)),
        ]
    );
    // src/u_init.c:127 Ranger[]: the first ARROW is +2, 50 to 59 of them.
    // The engine has no Ranger role yet, so look it up by C's role name.
    let ranger = c_role_kits("Ranger").unwrap()[0];
    let arrow = ranger.iter().find(|k| k.trotyp == Some(K::ARROW)).unwrap();
    assert_eq!(fields(arrow), kit(K::ARROW, 2, (50, 59)));
    // src/u_init.c:167-178 Wizard[]: a class-only ring entry keeps UNDEF_*.
    let ring = role_kit(RoleId::Wizard)[3];
    assert_eq!(ring.trotyp, None);
    assert_eq!(
        (ring.trspe, ring.trbless),
        (KitItem::UNDEF_SPE, KitItem::UNDEF_BLESS)
    );
    // src/u_init.c:666-670: a Barbarian has two kits.
    assert_eq!(c_role_kits("Barbarian").unwrap().len(), 2);
    // src/u_init.c:226, 236 inv_subs[].
    assert_eq!(
        race_kit_substitute(RaceId::Elf, K::DAGGER),
        Some(K::ELVEN_DAGGER)
    );
    assert_eq!(
        race_kit_substitute(RaceId::Orc, K::SPEAR),
        Some(K::ORCISH_SPEAR)
    );
    assert_eq!(race_kit_substitute(RaceId::Human, K::DAGGER), None);
}

#[test]
fn hitbon_material_and_bimanual_are_cs() {
    use nethacked_data::Material;
    let rules = Ruleset::vanilla();
    let def = |k: K| rules.item_by_id(k).unwrap();
    // include/objects.h:209-210: silver dagger, hitbon 2, SILVER, one-handed.
    assert_eq!(def(K::SILVER_DAGGER).hitbon(), 2);
    assert_eq!(def(K::SILVER_DAGGER).material(), Material::Silver);
    assert!(!def(K::SILVER_DAGGER).bimanual());
    // include/objects.h:345-346: dwarvish mattock, bimanual, hitbon -1, IRON.
    assert_eq!(def(K::DWARVISH_MATTOCK).hitbon(), -1);
    assert_eq!(def(K::DWARVISH_MATTOCK).material(), Material::Iron);
    assert!(def(K::DWARVISH_MATTOCK).bimanual());
    // include/objects.h:595-596: leather armor is LEATHER.
    assert_eq!(def(K::LEATHER_ARMOR).material(), Material::Leather);
    // include/objclass.h:12-35: C's values.
    assert_eq!(Material::Leather as u8, 7);
    assert_eq!(Material::DragonHide as u8, 10);
    assert_eq!(Material::Mineral as u8, 21);
}

use nethacked_data::{ItemKindId as K, Prop, Ruleset};
use nethacked_pack::{
    build_from_files, load_nhpack_bytes, nhpack_to_bytes, ruleset_hash, PackFiles,
};
fn files(patch: &str) -> PackFiles {
    PackFiles(std::collections::BTreeMap::from([
        (
            "pack.toml".into(),
            "id='property'\nname='Property'\nversion='1'\nbase='vanilla'\n".into(),
        ),
        (
            "items.toml".into(),
            format!("[[item]]\nname='red dragon scale mail'\n{patch}\n"),
        ),
    ]))
}
#[test]
fn authored_omission_preserves_source_clear_removes_source_and_conflict_rejects() {
    for (patch, expected) in [
        ("", Some(Prop::FireRes)),
        ("clear_worn_property=true", None),
        ("worn_property='fire_resistance'", Some(Prop::FireRes)),
    ] {
        let (pack, _) = build_from_files(&files(patch)).unwrap();
        let (loaded, _, _) = load_nhpack_bytes(&nhpack_to_bytes(&pack)).unwrap();
        assert_eq!(
            loaded.item_by_id(K::RED_DRAGON_SCALE_MAIL).unwrap().oprop,
            expected
        );
        assert_eq!(ruleset_hash(&loaded), pack.hash);
    }
    assert!(build_from_files(&files(
        "worn_property='fire_resistance'\nclear_worn_property=true"
    ))
    .is_err());
}
#[test]
fn absent_property_preserves_captured_pre_p07_export_hash_and_the_old_bundle_is_refused() {
    let mut rs = (*Ruleset::vanilla()).clone();
    rs.manifest = nethacked_data::PackManifest {
        id: "vanilla-export".into(),
        name: "Vanilla Export".into(),
        version: "0.1.0".into(),
        base: "vanilla".into(),
        description: "Exported vanilla NetHackED data".into(),
    };
    let mut json = serde_json::to_value(&rs).unwrap();
    for monster in json["monsters"].as_array_mut().unwrap() {
        monster
            .as_object_mut()
            .unwrap()
            .remove("corpse_timeout_policy");
        monster
            .as_object_mut()
            .unwrap()
            .remove("corpse_thaw_policy");
        for key in [
            "mr", "resists", "conveys", "color", "flags1", "flags2", "flags3",
        ] {
            monster.as_object_mut().unwrap().remove(key); // M5a X0: new fields
        }
        // M5a X1: C's other MS_* sounds are new; the old bundle had only these three
        if !["Leader", "Guardian", "Nemesis"].contains(&monster["msound"].as_str().unwrap()) {
            monster["msound"] = "Other".into();
        }
    }
    for item in json["items"].as_array_mut().unwrap() {
        item.as_object_mut().unwrap().remove("worn_property");
    }
    for art in json["artifacts"].as_array_mut().unwrap() {
        art.as_object_mut().unwrap().remove("powers"); // M7b X2: new field
    }
    // M7b X1: C's other four roles are new
    json["roles"].as_array_mut().unwrap().retain(|r| {
        !["Caveman", "Priest", "Ranger", "Samurai"].contains(&r["id"].as_str().unwrap())
    });
    for role in json["roles"].as_array_mut().unwrap() {
        role.as_object_mut().unwrap().remove("original_monster");
        role.as_object_mut().unwrap().remove("spells"); // M7a S1: new field
    }
    let legacy: Ruleset = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(&legacy).unwrap(), json);
    // Captured by pre-edit binary export/build, /tmp/netrust-p07-old.nhpack.
    // Rebaselined by M3 X1: the vanilla roles carry C's kits and skills.
    // Rebaselined by M3 R: roles carry no skill list (`RoleDef.skills` removed).
    let old_hash = "sha256:6721aac2e52be343164b87b62b46b987db9083ee9925c32202e443ac608f53f8";
    assert_eq!(ruleset_hash(&legacy), old_hash);
    let bundle =
        serde_json::json!({"format":1,"manifest":legacy.manifest,"ruleset":json,"hash":old_hash});
    // GR4-3: a bundle of the old format is refused; the old ruleset itself still reads
    let err = load_nhpack_bytes(&serde_json::to_vec(&bundle).unwrap()).unwrap_err();
    assert!(matches!(err, nethacked_pack::PackError::Format(1)), "{err}");
    assert_eq!(
        legacy
            .items
            .iter()
            .find(|i| i.id == Some(K::RED_DRAGON_SCALE_MAIL))
            .unwrap()
            .oprop,
        None
    );
}
#[test]
fn exported_custom_property_and_clear_schema_roundtrip() {
    let mut files = nethacked_pack::vanilla_pack_files();
    let mut items: nethacked_pack::ItemsToml = toml::from_str(&files.0["items.toml"]).unwrap();
    let mut custom = items
        .item
        .iter()
        .find(|i| i.name == "red dragon scale mail")
        .unwrap()
        .clone();
    custom.name = "owned custom suit".into();
    custom.new = true;
    items.item = vec![custom];
    files
        .0
        .insert("items.toml".into(), toml::to_string(&items).unwrap());
    let (pack, _) = build_from_files(&files).unwrap();
    let (loaded, _, _) = load_nhpack_bytes(&nhpack_to_bytes(&pack)).unwrap();
    assert_eq!(loaded.item("owned custom suit").unwrap().id, None);
    assert_eq!(
        loaded.item("owned custom suit").unwrap().oprop,
        Some(Prop::FireRes)
    );
    #[cfg(feature = "schema")]
    {
        let schema =
            serde_json::to_value(schemars::schema_for!(nethacked_pack::ItemPatch)).unwrap();
        assert!(schema["properties"].get("clear_worn_property").is_some());
        assert!(!schema["required"]
            .as_array()
            .unwrap()
            .contains(&"worn_property".into()));
    }
}
#[test]
fn worn_property_key_still_loads() {
    // The old pack key and value read as C's `oc_oprop` FIRE_RES (prop.h:15).
    let (pack, _) = build_from_files(&files("worn_property='fire_resistance'")).unwrap();
    let def = pack.ruleset.item_by_id(K::RED_DRAGON_SCALE_MAIL).unwrap();
    assert_eq!(def.oprop, Some(Prop::FireRes));
    let (pack, _) = build_from_files(&files("oprop='cold_res'")).unwrap();
    let def = pack.ruleset.item_by_id(K::RED_DRAGON_SCALE_MAIL).unwrap();
    assert_eq!(def.oprop, Some(Prop::ColdRes));
}

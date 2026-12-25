//! Integration tests for nethacked-pack: format, merge, validation, hash, diff, and integrity.

use std::fs;
use std::path::{Path, PathBuf};

use nethacked_data::roles::CharacterConfig;
use nethacked_data::ruleset::Ruleset;
use nethacked_pack::{
    build, diff, load_nhpack, read_pack_dir, resolve, ruleset_hash, validate, write_nhpack,
    PackError,
};
use nethacked_sim::SimulationWorld;
use proptest::prelude::*;

fn temp_pack_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nethacked-pack-test-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_vanilla_manifest(dir: &Path, id: &str) {
    let manifest = format!(
        r#"id = "{id}"
name = "Test Pack"
version = "1.0.0"
base = "vanilla"
description = "A test pack"
"#
    );
    fs::write(dir.join("pack.toml"), manifest).unwrap();
}

#[test]
fn test_patch_jackal_level() {
    let dir = temp_pack_dir("patch-jackal");
    write_vanilla_manifest(&dir, "patch-jackal");

    fs::write(
        dir.join("monsters.toml"),
        r#"
[[monster]]
name = "jackal"
level = 3
"#,
    )
    .unwrap();

    let (nhpack, report) = build(&dir).unwrap();
    assert!(report.is_ok());

    let jackal = nhpack.ruleset.monster("jackal").expect("jackal exists");
    assert_eq!(jackal.level, 3);

    let vanilla = Ruleset::vanilla();
    let v_jackal = vanilla.monster("jackal").unwrap();
    assert_eq!(jackal.glyph, v_jackal.glyph);
    assert_eq!(jackal.speed, v_jackal.speed);
    assert_eq!(jackal.ac, v_jackal.ac);
    assert_eq!(jackal.base_hp, v_jackal.base_hp);
}

#[test]
fn test_add_dire_jackal() {
    let dir = temp_pack_dir("add-dire-jackal");
    write_vanilla_manifest(&dir, "add-dire-jackal");

    fs::write(
        dir.join("monsters.toml"),
        r#"
[[monster]]
name = "dire jackal"
new = true
glyph = "d"
base_hp = 10
max_hp = 10
ac = 5
level = 2
speed = 14
alignment = "Neutral"
intrinsics = {}
attacks = [{ at = "Bite", ad = "Phys", n = 2, d = 4 }]
size = "Medium"
peaceful_by_default = false
always_hostile = true
maligntyp = 0
msound = "Other"
is_human = false
is_unique = false
mindless = false
ai_behavior = "MeleeHunter"
abilities = []
"#,
    )
    .unwrap();

    let (nhpack, report) = build(&dir).unwrap();
    assert!(report.is_ok());

    let dire = nhpack
        .ruleset
        .monster("dire jackal")
        .expect("dire jackal exists");
    assert_eq!(dire.id, None);
    assert!(!dire.sample_hp);
    assert_eq!(dire.level, 2);
    assert_eq!(dire.speed, 14);
    assert_eq!(dire.ac, 5);

    // Test missing field on new monster
    let dir_bad = temp_pack_dir("add-bad-dire-jackal");
    write_vanilla_manifest(&dir_bad, "add-bad-dire-jackal");
    fs::write(
        dir_bad.join("monsters.toml"),
        r#"
[[monster]]
name = "broken jackal"
new = true
glyph = "d"
base_hp = 10
max_hp = 10
ac = 5
speed = 14
alignment = "Neutral"
intrinsics = {}
attacks = [{ at = "Bite", ad = "Phys", n = 2, d = 4 }]
size = "Medium"
peaceful_by_default = false
always_hostile = true
maligntyp = 0
msound = "Other"
is_human = false
is_unique = false
mindless = false
ai_behavior = "MeleeHunter"
abilities = []
"#,
    )
    .unwrap();

    let err = build(&dir_bad).unwrap_err();
    match err {
        PackError::Resolve(diag) => {
            assert_eq!(diag.entry, "broken jackal");
            assert_eq!(diag.field, Some("level".into()));
        }
        other => panic!("expected Resolve error, got {other:?}"),
    }
}

#[test]
fn pack_added_monsters_spawn_in_ordinary_rooms_with_generation_filters() {
    use nethacked_types::BranchId;

    for peaceful in [false, true] {
        let dir = temp_pack_dir(&format!("ordinary-room-custom-{peaceful}"));
        write_vanilla_manifest(&dir, "ordinary-room-custom");
        // Isolate the custom candidates using authored patches, leaving every
        // vanilla definition available for world initialization and items.
        let mut monsters = String::new();
        for def in &Ruleset::vanilla().monsters {
            monsters.push_str(&format!(
                "[[monster]]\nname = {:?}\nfrequency = 0\n",
                def.name
            ));
        }
        for (name, frequency, difficulty, flags) in [
            ("dire jackal", 7, 2, "[\"geno\"]"),
            ("silent jackal", 0, 2, "[]"),
            ("forbidden jackal", 7, 2, "[\"nogen\"]"),
            ("overpowered jackal", 7, 99, "[]"),
        ] {
            monsters.push_str(&format!(
                r#"
[[monster]]
name = "{name}"
new = true
glyph = "d"
base_hp = 17
max_hp = 17
ac = -3
level = 2
speed = 19
alignment = "Neutral"
intrinsics = {{ fire_resistance = true }}
attacks = [{{ at = "Bite", ad = "Phys", n = 2, d = 4 }}]
size = "Medium"
peaceful_by_default = {peaceful}
always_hostile = false
maligntyp = 0
msound = "Other"
is_human = false
is_unique = false
mindless = false
ai_behavior = "MeleeHunter"
abilities = []
frequency = {frequency}
difficulty = {difficulty}
gen_flags = {flags}
"#
            ));
        }
        fs::write(dir.join("monsters.toml"), monsters).unwrap();
        let (pack, report) = build(&dir).unwrap();
        assert!(report.is_ok(), "{report:?}");
        let path = dir.join("custom.nhpack");
        write_nhpack(&pack, &path).unwrap();
        let (rules, reference) = load_nhpack(&path).unwrap();
        let def = rules.monster("dire jackal").unwrap();
        assert_eq!(def.id, None);
        assert_eq!(def.frequency, 7);
        assert!(!def.sample_hp);

        for exclusion in ["none", "species", "class"] {
            let mut spawned = 0;
            for seed in 0..8 {
                let mut world = SimulationWorld::new_with_character_and_ruleset(
                    seed,
                    CharacterConfig::default(),
                    rules.clone(),
                    reference.clone(),
                );
                // Discard the starting floor's population before requesting a
                // real new floor through the same generator used by stairs.
                let old_ids: Vec<_> = world
                    .arena
                    .actors
                    .iter()
                    .filter_map(|(id, _)| (id != world.player_id).then_some(id))
                    .collect();
                for id in old_ids {
                    world.arena.actors.remove(id);
                }
                match exclusion {
                    "species" => {
                        world.genocide_by_name("dire jackal");
                    }
                    "class" => {
                        let dogs = rules
                            .monsters
                            .iter()
                            .filter(|d| d.glyph == 'd' && d.gen_flags.iter().any(|f| f == "geno"));
                        for dog in dogs {
                            world.genocide_by_name(&dog.name);
                        }
                    }
                    _ => {}
                }
                world.arena.actors[world.player_id].alignment = nethacked_types::Alignment::Lawful;
                world.unpack_or_generate_level(BranchId::DungeonsOfDoom, 4);
                assert!(world.level.rooms.len() > 2);
                let actors: Vec<_> = world
                    .arena
                    .actors
                    .iter()
                    .filter(|(id, _)| *id != world.player_id)
                    .map(|(_, actor)| actor)
                    // C's mk_trap_statue makes a model of the statue and lets it go (mongone)
                    .filter(|a| !a.is_dead)
                    // C's shkinit, priestini and mkshobj_at ask for these: no frequency chooses them
                    .filter(|a| {
                        !["shopkeeper", "aligned cleric"].contains(&a.name.as_str())
                            && !a.name.ends_with("mimic")
                    })
                    .collect();
                if exclusion != "none" {
                    assert!(actors.is_empty(), "{exclusion}, seed {seed}: {actors:?}");
                    continue;
                }
                for actor in actors {
                    spawned += 1;
                    assert_eq!(actor.name, "dire jackal");
                    assert_eq!((actor.hp, actor.max_hp), (17, 17));
                    assert_eq!((actor.level, actor.ac, actor.speed), (2, -3, 19));
                    assert!(actor.intrinsics.fire_resistance);
                    assert_eq!(actor.is_peaceful, peaceful);
                    assert_eq!(
                        actor.malign,
                        nethacked_core::calculate_malign(
                            0,
                            world.arena.actors.get(world.player_id).unwrap().alignment,
                            peaceful,
                            false,
                            peaceful,
                            false,
                        )
                    );
                    assert!(world.level.is_passable(actor.coord));
                }
            }
            if exclusion == "none" {
                assert!(
                    spawned > 0,
                    "custom species must spawn, peaceful={peaceful}"
                );
            }
        }
    }
}

#[test]
fn test_remove_monster() {
    let dir = temp_pack_dir("remove-monster");
    write_vanilla_manifest(&dir, "remove-monster");

    // Remove non-required monster (goblin)
    fs::write(
        dir.join("monsters.toml"),
        r#"
[[monster]]
name = "goblin"
remove = true
"#,
    )
    .unwrap();

    let (nhpack, report) = build(&dir).unwrap();
    assert!(report.is_ok());
    assert!(nhpack.ruleset.monster("goblin").is_none());

    // Remove required monster (shopkeeper) -> validation error
    let dir_req = temp_pack_dir("remove-shopkeeper");
    write_vanilla_manifest(&dir_req, "remove-shopkeeper");
    fs::write(
        dir_req.join("monsters.toml"),
        r#"
[[monster]]
name = "shopkeeper"
remove = true
"#,
    )
    .unwrap();

    let err = build(&dir_req).unwrap_err();
    match err {
        PackError::Invalid(report) => {
            let found = report
                .errors
                .iter()
                .any(|d| d.entry == "shopkeeper" && d.message.contains("engine-required"));
            assert!(found, "expected shopkeeper removal diagnostic in errors");
        }
        other => panic!("expected Invalid error, got {other:?}"),
    }
}

#[test]
fn test_unknown_field() {
    let dir = temp_pack_dir("unknown-field");
    write_vanilla_manifest(&dir, "unknown-field");

    fs::write(
        dir.join("monsters.toml"),
        r#"
[[monster]]
name = "jackal"
levle = 3
"#,
    )
    .unwrap();

    let err = read_pack_dir(&dir).unwrap_err();
    match err {
        PackError::Toml { file, message } => {
            assert_eq!(file, "monsters.toml");
            assert!(
                message.contains("levle") || message.contains("unknown field"),
                "message was: {message}"
            );
        }
        other => panic!("expected Toml error, got {other:?}"),
    }
}

#[test]
fn test_range_validation_rules() {
    let test_cases = [
        ("monsters.toml", "[[monster]]\nname = \"jackal\"\nlevel = 128", "level"),
        ("monsters.toml", "[[monster]]\nname = \"jackal\"\nspeed = 61", "speed"),
        ("monsters.toml", "[[monster]]\nname = \"jackal\"\nac = 21", "ac"),
        ("monsters.toml", "[[monster]]\nname = \"jackal\"\nac = -21", "ac"),
        ("monsters.toml", "[[monster]]\nname = \"jackal\"\nbase_hp = 0", "base_hp"),
        ("monsters.toml", "[[monster]]\nname = \"jackal\"\nmax_hp = 10001", "max_hp"),
        ("monsters.toml", "[[monster]]\nname = \"jackal\"\nbase_hp = 50\nmax_hp = 10", "base_hp"),
        ("monsters.toml", "[[monster]]\nname = \"jackal\"\nglyph = \"🦀\"", "glyph"),
        ("monsters.toml", "[[monster]]\nname = \"jackal\"\nattacks = [{ at = \"Bite\", ad = \"Phys\", n = 1, d = 0 }]", "attacks"),
        ("items.toml", "[[item]]\nname = \"dagger\"\nweight = 10001", "weight"),
        ("items.toml", "[[item]]\nname = \"dagger\"\ncost = 1000001", "cost"),
        ("items.toml", "[[item]]\nname = \"dagger\"\ndamage_small = [1, 0]", "damage_small"),
    ];

    for (file, content, expected_field) in test_cases {
        let dir = temp_pack_dir(&format!("range-{expected_field}"));
        write_vanilla_manifest(&dir, "range-test");
        fs::write(dir.join(file), content).unwrap();

        let res = build(&dir);
        assert!(
            res.is_err(),
            "expected error for {file} with field {expected_field}"
        );
        match res.unwrap_err() {
            PackError::Invalid(report) => {
                let found = report
                    .errors
                    .iter()
                    .any(|d| d.field.as_deref() == Some(expected_field));
                assert!(
                    found,
                    "expected diagnostic for field '{expected_field}' in errors: {:?}",
                    report.errors
                );
            }
            other => panic!("expected Invalid error for {expected_field}, got {other:?}"),
        }
    }
}

#[test]
fn test_hash_determinism_and_tamper_rejection() {
    let dir = temp_pack_dir("hash-test");
    write_vanilla_manifest(&dir, "hash-test");
    fs::write(
        dir.join("monsters.toml"),
        "[[monster]]\nname = \"jackal\"\nlevel = 3\n",
    )
    .unwrap();

    let (nhpack1, _) = build(&dir).unwrap();
    let hash1 = ruleset_hash(&nhpack1.ruleset);
    assert_eq!(nhpack1.hash, hash1);

    // Save nhpack
    let nhpack_file = dir.join("test.nhpack");
    write_nhpack(&nhpack1, &nhpack_file).unwrap();

    // Load nhpack successfully
    let (loaded_rs, loaded_ref) = load_nhpack(&nhpack_file).unwrap();
    assert_eq!(loaded_ref.hash, hash1);
    assert_eq!(loaded_rs.monster("jackal").unwrap().level, 3);

    // Tamper one value in the file
    let mut json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&nhpack_file).unwrap()).unwrap();
    // Tamper a monster value inside ruleset
    json["ruleset"]["monsters"][0]["level"] = serde_json::json!(42);
    fs::write(&nhpack_file, serde_json::to_string_pretty(&json).unwrap()).unwrap();

    let tamper_err = load_nhpack(&nhpack_file).unwrap_err();
    match tamper_err {
        PackError::Hash { expected, found } => {
            assert_eq!(expected, hash1);
            assert_ne!(found, hash1);
        }
        other => panic!("expected Hash mismatch error, got {other:?}"),
    }

    // Tamper format version
    json["format"] = serde_json::json!(3);
    fs::write(&nhpack_file, serde_json::to_string_pretty(&json).unwrap()).unwrap();

    let format_err = load_nhpack(&nhpack_file).unwrap_err();
    match format_err {
        PackError::Format(v) => assert_eq!(v, 3),
        other => panic!("expected Format error, got {other:?}"),
    }
}

#[test]
fn test_diff_exact_and_deterministic() {
    let vanilla = Ruleset::vanilla();
    assert!(diff(&vanilla, &vanilla).is_empty());

    let dir = temp_pack_dir("diff-test");
    write_vanilla_manifest(&dir, "vanilla"); // keep id same as vanilla for pure table diff
    fs::write(
        dir.join("monsters.toml"),
        "[[monster]]\nname = \"jackal\"\nlevel = 4\n",
    )
    .unwrap();

    let (nhpack, _) = build(&dir).unwrap();
    let diffs = diff(&vanilla, &nhpack.ruleset);

    // Filter to monsters diff
    let m_diffs: Vec<_> = diffs.iter().filter(|d| d.table == "monsters").collect();
    assert_eq!(m_diffs.len(), 1);
    assert_eq!(m_diffs[0].entry, "jackal");
    assert_eq!(m_diffs[0].field, "level");
    assert_eq!(m_diffs[0].after, "4");

    // Output order deterministic across 10 runs
    for _ in 0..10 {
        let repeat_diffs = diff(&vanilla, &nhpack.ruleset);
        assert_eq!(diffs, repeat_diffs);
    }
}

#[test]
fn test_i18n_warnings() {
    let dir = temp_pack_dir("i18n-warnings");
    write_vanilla_manifest(&dir, "i18n-test");
    fs::write(
        dir.join("monsters.toml"),
        r#"
[[monster]]
name = "dire jackal"
new = true
glyph = "d"
base_hp = 10
max_hp = 10
ac = 5
level = 2
speed = 14
alignment = "Neutral"
intrinsics = {}
attacks = [{ at = "Bite", ad = "Phys", n = 2, d = 4 }]
size = "Medium"
peaceful_by_default = false
always_hostile = true
maligntyp = 0
msound = "Other"
is_human = false
is_unique = false
mindless = false
ai_behavior = "MeleeHunter"
abilities = []
"#,
    )
    .unwrap();

    let i18n_dir = dir.join("i18n");
    fs::create_dir_all(&i18n_dir).unwrap();
    fs::write(
        i18n_dir.join("uk.toml"),
        "# missing dire jackal translation\n",
    )
    .unwrap();

    let (_, report) = build(&dir).unwrap();
    assert!(report.is_ok());
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].file, "i18n/uk.toml");
    assert_eq!(report.warnings[0].entry, "dire jackal");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn prop_patch_monsters(
        lvl in 0u32..=49,
        ac in -20i32..=20,
        spd in 0u32..=60
    ) {
        let vanilla = Ruleset::vanilla();
        let pack_monsters = vec![nethacked_pack::MonsterPatch {
            name: "jackal".into(),
            level: Some(lvl),
            ac: Some(ac),
            speed: Some(spd),
            ..Default::default()
        }];

        let pack_dir = nethacked_pack::PackDir {
            manifest: nethacked_pack::PackToml {
                id: "prop-test".into(),
                name: "Prop Test".into(),
                version: "1.0.0".into(),
                base: "vanilla".into(),
                description: None,
            },
            monsters: pack_monsters,
            items: Vec::new(),
            roles: Vec::new(),
            i18n: std::collections::BTreeMap::new(),
        };

        let resolved = resolve(&pack_dir, &vanilla).expect("resolve must succeed");
        let rep = validate(&resolved);
        prop_assert!(rep.is_ok());

        let j = resolved.monster("jackal").unwrap();
        prop_assert_eq!(j.level, lvl);
        prop_assert_eq!(j.ac, ac);
        prop_assert_eq!(j.speed, spd);

        let d = diff(&vanilla, &resolved);
        let jackal_diffs: Vec<_> = d.iter().filter(|e| e.table == "monsters" && e.entry == "jackal").collect();
        for entry in jackal_diffs {
            prop_assert!(["level", "ac", "speed"].contains(&entry.field.as_str()));
        }
    }
}

#[test]
fn hp_override_policy_is_fixed_unless_explicitly_sampled() {
    let vanilla = Ruleset::vanilla();
    let dir = temp_pack_dir("hp-policy");
    write_vanilla_manifest(&dir, "hp-policy");
    for sampled in [false, true] {
        let extra = if sampled { "sample_hp = true\n" } else { "" };
        fs::write(
            dir.join("monsters.toml"),
            format!("[[monster]]\nname = \"jackal\"\nbase_hp = 11\nmax_hp = 17\n{extra}"),
        )
        .unwrap();
        let (built, report) = build(&dir).unwrap();
        assert!(report.is_ok());
        let def = built.ruleset.monster("jackal").unwrap();
        assert_eq!((def.base_hp, def.max_hp, def.sample_hp), (11, 17, sampled));
        assert!(vanilla.monster("jackal").unwrap().sample_hp);
    }
}

#[test]
fn old_fixed_hp_pack_loads_without_changing_its_hash() {
    let mut rules = (*Ruleset::vanilla()).clone();
    for def in &mut rules.monsters {
        def.sample_hp = false;
    }
    let bundle = nethacked_pack::NhPack {
        format: nethacked_pack::PACK_FORMAT_VERSION,
        manifest: rules.manifest.clone(),
        hash: ruleset_hash(&rules),
        ruleset: rules,
    };
    let bytes = nethacked_pack::nhpack_to_bytes(&bundle);
    // False is omitted, preserving the pre-sampling canonical representation.
    assert!(!std::str::from_utf8(&bytes).unwrap().contains("sample_hp"));
    let (loaded, reference, _) = nethacked_pack::load_nhpack_bytes(&bytes).unwrap();
    assert_eq!(reference.hash, bundle.hash);
    assert!(loaded.monsters.iter().all(|def| !def.sample_hp));
}

#[test]
fn old_item_weights_load_missing_without_changing_hash() {
    let mut rules = (*Ruleset::vanilla()).clone();
    for item in &mut rules.items {
        item.generation_weight = 0;
        item.generation_weight_missing = true;
    }
    let bundle = nethacked_pack::NhPack {
        format: nethacked_pack::PACK_FORMAT_VERSION,
        manifest: rules.manifest.clone(),
        hash: ruleset_hash(&rules),
        ruleset: rules,
    };
    let bytes = nethacked_pack::nhpack_to_bytes(&bundle);
    let (loaded, reference, _) = nethacked_pack::load_nhpack_bytes(&bytes).unwrap();
    assert_eq!(reference.hash, bundle.hash);
    assert!(loaded.items.iter().all(|i| i.generation_weight == 0));
    assert!(!std::str::from_utf8(&bytes)
        .unwrap()
        .contains("generation_weight"));
}

#[test]
fn the_pack_key_initialization_is_gone() {
    let dir = temp_pack_dir("item-profile");
    write_vanilla_manifest(&dir, "item-profile");
    let custom = r#"
[[item]]
name = "custom camera"
new = true
class = "Tool"
weight = 17
cost = 30
damage_small = [0, 0]
damage_large = [0, 0]
ac_bonus = 0
is_container = false
is_bag_of_holding = false
oc_magic = false
nutrition = 0
"#;
    fs::write(dir.join("items.toml"), custom).unwrap();
    let (built, report) = build(&dir).unwrap();
    assert!(report.is_ok());
    assert_eq!(built.ruleset.item("custom camera").unwrap().weight, 17);
    // The parser rejects the key as unknown (M4 owner answer 5).
    for profile in [
        r#"{ kind = "tool", charges = "camera" }"#,
        r#"{ kind = "wand", charges = "standard" }"#,
    ] {
        fs::write(
            dir.join("items.toml"),
            format!("{custom}initialization = {profile}\n"),
        )
        .unwrap();
        assert!(build(&dir).is_err());
    }
}

/// The engine fills a box by its kind and weighs it by these flags, so a pack
/// cannot set them apart (C has the kind alone: obj.h `Is_container`).
#[test]
fn a_built_in_item_keeps_its_container_flags() {
    use nethacked_data::ItemKindId as K;
    for (id, container, holding) in [
        (K::SACK, false, false),
        (K::SACK, true, true),
        (K::BAG_OF_HOLDING, true, false),
        (K::BAG_OF_HOLDING, false, true),
        (K::CHEST, true, true),
        (K::APPLE, true, false),
    ] {
        let mut rules = (*nethacked_data::ruleset::Ruleset::vanilla()).clone();
        let def = rules.items.iter_mut().find(|d| d.id == Some(id)).unwrap();
        (def.is_container, def.is_bag_of_holding) = (container, holding);
        let report = nethacked_pack::validate(&rules);
        let fields: Vec<_> = report.errors.iter().map(|e| e.field.as_deref()).collect();
        assert_eq!(fields, [Some("is_container/is_bag_of_holding")], "{id:?}");
    }
}

#[test]
fn generation_weight_is_validated() {
    use nethacked_data::ItemKindId;
    let mut rules = (*Ruleset::vanilla()).clone();
    assert!(nethacked_pack::validate(&rules).errors.is_empty());
    let index = rules
        .items
        .iter()
        .position(|d| d.id == Some(ItemKindId::SACK))
        .unwrap();
    rules.items[index].generation_weight = 10001;
    assert!(nethacked_pack::validate(&rules)
        .errors
        .iter()
        .any(|d| d.message.contains("generation_weight")));
}

#[test]
fn old_corpse_body_facts_load_defaults_and_preserve_canonical_hash() {
    let mut rules = (*Ruleset::vanilla()).clone();
    for def in &mut rules.monsters {
        def.body_weight = 0;
        def.corpse_nutrition = 0;
    }
    let bundle = nethacked_pack::NhPack {
        format: nethacked_pack::PACK_FORMAT_VERSION,
        manifest: rules.manifest.clone(),
        hash: ruleset_hash(&rules),
        ruleset: rules,
    };
    let bytes = nethacked_pack::nhpack_to_bytes(&bundle);
    let json = std::str::from_utf8(&bytes).unwrap();
    assert!(!json.contains("body_weight") && !json.contains("corpse_nutrition"));
    let (loaded, reference, _) = nethacked_pack::load_nhpack_bytes(&bytes).unwrap();
    assert_eq!(reference.hash, bundle.hash);
    assert!(loaded
        .monsters
        .iter()
        .all(|m| m.body_weight == 0 && m.corpse_nutrition == 0));
    let mut changed = (*loaded).clone();
    changed.monsters[0].body_weight = 19;
    assert_ne!(ruleset_hash(&changed), reference.hash);
    changed.monsters[0].body_weight = 0;
    changed.monsters[0].corpse_nutrition = 20;
    assert_ne!(ruleset_hash(&changed), reference.hash);
}

#[test]
fn artifact_metadata_rejects_invalid_identity_and_duplicate_at_pack_boundary() {
    let mut rs = (*Ruleset::vanilla()).clone();
    assert!(validate(&rs).errors.is_empty());
    rs.artifacts[0].id = "ART_FAKED".into();
    assert!(validate(&rs)
        .errors
        .iter()
        .any(|d| d.field.as_deref() == Some("artifacts")));
    let mut rs = (*Ruleset::vanilla()).clone();
    rs.artifacts.push(rs.artifacts[0].clone());
    assert!(validate(&rs)
        .errors
        .iter()
        .any(|d| d.field.as_deref() == Some("artifacts")));
    let mut rs = (*Ruleset::vanilla()).clone();
    rs.artifacts[0].base = rs.artifacts[0].item;
    assert!(validate(&rs)
        .errors
        .iter()
        .any(|d| d.field.as_deref() == Some("artifacts")));
}

#[test]
fn old_compiled_ruleset_preserves_canonical_hash_when_new_metadata_is_absent() {
    let mut value = serde_json::to_value(&*Ruleset::vanilla()).unwrap();
    value.as_object_mut().unwrap().remove("artifacts");
    for item in value["items"].as_array_mut().unwrap() {
        item.as_object_mut().unwrap().remove("unique");
    }
    let old_json = serde_json::to_vec(&value).unwrap();
    let rs: Ruleset = serde_json::from_slice(&old_json).unwrap();
    assert_eq!(
        serde_json::to_vec(&serde_json::to_value(&rs).unwrap()).unwrap(),
        old_json
    );
}

#[test]
fn old_compiled_artifact_metadata_defaults_load_with_verified_hash_in_the_current_format() {
    let mut value = serde_json::to_value(&*Ruleset::vanilla()).unwrap();
    value.as_object_mut().unwrap().remove("artifacts");
    for item in value["items"].as_array_mut().unwrap() {
        item.as_object_mut().unwrap().remove("unique");
    }
    let old: Ruleset = serde_json::from_value(value.clone()).unwrap();
    let hash = ruleset_hash(&old);
    let packed =
        serde_json::json!({"format":1,"manifest":value["manifest"],"ruleset":value,"hash":hash});
    // GR4-3: the old format is refused; the same bundle of the current format loads
    assert!(matches!(
        nethacked_pack::load_nhpack_bytes(&serde_json::to_vec(&packed).unwrap()),
        Err(PackError::Format(1))
    ));
    let mut packed = packed;
    packed["format"] = serde_json::json!(nethacked_pack::PACK_FORMAT_VERSION);
    let (loaded, reference, _) =
        nethacked_pack::load_nhpack_bytes(&serde_json::to_vec(&packed).unwrap()).unwrap();
    assert_eq!(reference.hash, hash);
    assert!(loaded.artifacts.is_empty());
    assert_eq!(
        loaded.artifact_id_for_item("Excalibur"),
        Some("ART_EXCALIBUR")
    );
}

/// The items named `name` that lie on the hero's level.
fn floor_items<'a>(world: &'a SimulationWorld, name: &str) -> Vec<&'a nethacked_arena::ItemRecord> {
    world
        .arena
        .items
        .values()
        .filter(|i| {
            matches!(i.location, nethacked_arena::ItemLocation::Floor(..)) && i.name == name
        })
        .collect()
}

/// A world of `rules` with no pet, whose draws at the start would move the items, and with
/// nothing on the floor of its first level.
fn lone_world(
    seed: u64,
    rules: &std::sync::Arc<Ruleset>,
    reference: &nethacked_data::ruleset::RulesetRef,
) -> SimulationWorld {
    let mut world = SimulationWorld::new_with_character_and_ruleset(
        seed,
        CharacterConfig {
            pettype: nethacked_data::PetType::None,
            ..CharacterConfig::default()
        },
        rules.clone(),
        reference.clone(),
    );
    world
        .arena
        .items
        .retain(|_, i| !matches!(i.location, nethacked_arena::ItemLocation::Floor(..)));
    world
}

#[test]
fn authored_owned_items_reach_public_levels_and_replay_full_saves() {
    use nethacked_types::{BranchId, ItemClass};
    let dir = temp_pack_dir("owned-room-items");
    write_vanilla_manifest(&dir, "owned-room-items");
    let mut items = String::new();
    for d in &Ruleset::vanilla().items {
        items.push_str(&format!(
            "[[item]]\nname = {:?}\ngeneration_weight = 0\n",
            d.name
        ));
    }
    for (name, weight) in [("owned camera", 17), ("disabled camera", 0)] {
        items.push_str(&format!(
            r#"
[[item]]
name = "{name}"
new = true
class = "Tool"
weight = 19
cost = 73
damage_small = [2, 7]
damage_large = [3, 8]
ac_bonus = 0
is_container = false
is_bag_of_holding = false
oc_magic = false
nutrition = 0
generation_weight = {weight}
"#
        ));
    }
    fs::write(dir.join("items.toml"), items).unwrap();
    // Keep the pinned custom-item stream independent of variable monster sex.
    // Author these owned flags into the bundle so its hash/reference and full
    // save continuation still describe exactly the loaded ruleset.
    let mut monsters = String::new();
    for def in &Ruleset::vanilla().monsters {
        if def.fixed_sex().is_none() {
            let mut flags = def.flags.clone();
            flags.push("male".into());
            monsters.push_str(&format!(
                "[[monster]]\nname = {:?}\nflags = {:?}\n",
                def.name, flags
            ));
        }
    }
    fs::write(dir.join("monsters.toml"), monsters).unwrap();

    let (pack, report) = build(&dir).unwrap();
    assert!(report.is_ok(), "{report:?}");
    let path = dir.join("custom.nhpack");
    write_nhpack(&pack, &path).unwrap();
    let (rules, reference) = load_nhpack(&path).unwrap();
    assert_eq!(rules.item("owned camera").unwrap().id, None);
    assert!(
        !rules
            .item("disabled camera")
            .unwrap()
            .generation_weight_missing
    );
    assert_eq!(ruleset_hash(&rules), pack.hash);
    let mut world = (0..100)
        .map(|seed| lone_world(seed, &rules, &reference))
        .find(|world| {
            let mut probe = world.clone();
            probe.unpack_or_generate_level(BranchId::DungeonsOfDoom, 4);
            !floor_items(&probe, "owned camera").is_empty()
        })
        .expect("some seed's depth 4 holds the custom item");
    let save = world.to_save_json().unwrap();
    let mut loaded = SimulationWorld::from_save_json(&save, rules, &reference).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&save).unwrap(),
        serde_json::from_str::<serde_json::Value>(&loaded.to_save_json().unwrap()).unwrap()
    );
    world.unpack_or_generate_level(BranchId::DungeonsOfDoom, 4);
    loaded.unpack_or_generate_level(BranchId::DungeonsOfDoom, 4);
    let floor = floor_items(&world, "owned camera");
    assert!(!floor.is_empty(), "the seed's depth 4 has a custom item");
    for item in floor {
        assert_eq!((item.class, item.weight), (ItemClass::Tool, 19));
        let def = world.ruleset.item(&item.name).unwrap();
        assert_eq!(
            (def.cost, def.damage_small, def.damage_large),
            (73, (2, 7), (3, 8))
        );
        // a pack's own item has its class's defaults: mkobj does not read the
        // pack key `initialization`, which goes away (M4 owner answer 5)
        assert_eq!(item.enchantment, 0);
    }
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&world.to_save_json().unwrap()).unwrap(),
        serde_json::from_str::<serde_json::Value>(&loaded.to_save_json().unwrap()).unwrap()
    );
    world.unpack_or_generate_level(BranchId::DungeonsOfDoom, 5);
    loaded.unpack_or_generate_level(BranchId::DungeonsOfDoom, 5);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&world.to_save_json().unwrap()).unwrap(),
        serde_json::from_str::<serde_json::Value>(&loaded.to_save_json().unwrap()).unwrap()
    );
    fs::remove_dir_all(dir).unwrap();
}

/// GR4-3: a bundle of an older format (v0.7 wrote 1) is refused, with the way out in the message.
#[test]
fn a_bundle_of_the_old_format_is_refused_with_what_to_do() {
    let (pack, _) =
        nethacked_pack::build_from_files(&nethacked_pack::vanilla_pack_files()).unwrap();
    assert_eq!(nethacked_pack::PACK_FORMAT_VERSION, 2);
    let mut json = serde_json::to_value(&pack).unwrap();
    json["format"] = serde_json::json!(1);
    let err = nethacked_pack::load_nhpack_bytes(&serde_json::to_vec(&json).unwrap()).unwrap_err();
    assert!(matches!(err, PackError::Format(1)));
    let text = err.to_string();
    assert!(
        text.contains("version 1") && text.contains("Build the pack again"),
        "{text}"
    );
}

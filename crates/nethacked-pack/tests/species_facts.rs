//! M5a repair (GR4-1 to GR4-3): one definition gives one answer, and a pack can write the species
//! facts of C in words.

use nethacked_data::mondata;
use nethacked_data::monsters::MonsterSpeciesId;
use nethacked_data::ruleset::{MonsterDef, Ruleset};
use nethacked_pack::{build_from_files, vanilla_pack_files, PackError, PackFiles};
use nethacked_types::MResist;

fn pack_with(monsters: &str) -> PackFiles {
    let mut files = vanilla_pack_files();
    files.0.insert("monsters.toml".into(), monsters.into());
    files
}

fn build(monsters: &str) -> Ruleset {
    build_from_files(&pack_with(monsters)).unwrap().0.ruleset
}

fn error_of(monsters: &str) -> String {
    match build_from_files(&pack_with(monsters)) {
        Err(e @ PackError::Resolve(_)) => e.to_string(),
        other => panic!("expected a resolution error, got {:?}", other.map(|_| ())),
    }
}

const NEW_WOLF: &str = r#"
[[monster]]
name = "pack wolf"
new = true
glyph = "d"
base_hp = 10
max_hp = 10
ac = 5
level = 3
speed = 12
alignment = "Neutral"
intrinsics = { fire_resistance = true, see_invisible = true }
attacks = [{ at = "Bite", ad = "Phys", n = 1, d = 6 }]
size = "Medium"
peaceful_by_default = false
always_hostile = true
maligntyp = 0
msound = "Other"
is_human = false
is_unique = true
mindless = true
ai_behavior = "MeleeHunter"
abilities = []
"#;

#[test]
fn the_boolean_fields_of_a_new_species_reach_the_words() {
    let rs = build(NEW_WOLF);
    let wolf = rs.monster("pack wolf").unwrap();
    assert!(wolf.always_hostile && mondata::always_hostile(wolf));
    assert!(mondata::mindless(wolf));
    assert!(mondata::perceives(wolf));
    assert!(mondata::unique_corpstat(wolf));
    assert!(!mondata::always_peaceful(wolf) && !mondata::is_human(wolf));
    assert!(wolf.resists.intersects(MResist::FIRE));
    // the example pack of the repository
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/examples/hard-mode");
    let (pack, _) = nethacked_pack::build(&dir).unwrap();
    let jackal = pack.ruleset.monster("dire jackal").unwrap();
    assert!(jackal.always_hostile && mondata::always_hostile(jackal));
}

#[test]
fn the_boolean_fields_of_a_patch_reach_the_words_and_back() {
    let rs = build(
        r#"
[[monster]]
name = "hill orc"
always_hostile = false
peaceful_by_default = true
mindless = true
is_human = true
is_unique = true
intrinsics = { fire_resistance = true, see_invisible = true }
"#,
    );
    let orc = rs.monster_by_id(MonsterSpeciesId::HILL_ORC).unwrap();
    assert!(mondata::always_peaceful(orc) && !mondata::always_hostile(orc));
    assert!(mondata::mindless(orc) && mondata::is_human(orc));
    assert!(mondata::unique_corpstat(orc) && mondata::perceives(orc));
    assert!(orc.resists.intersects(MResist::FIRE));
    assert_eq!(orc.m2_race, Some(nethacked_data::RaceId::Human));
    // a field taken away takes its bit away
    let rs = build("[[monster]]\nname = \"red dragon\"\nintrinsics = {}\n");
    let dragon = rs.monster_by_id(MonsterSpeciesId::RED_DRAGON).unwrap();
    assert!(!dragon.resists.intersects(MResist::FIRE));
    assert!(!dragon.intrinsics.fire_resistance);
    // `flags` alone writes the booleans
    let rs = build("[[monster]]\nname = \"hill orc\"\nflags = [\"peaceful\", \"mindless\"]\n");
    let orc = rs.monster_by_id(MonsterSpeciesId::HILL_ORC).unwrap();
    assert!(
        orc.peaceful_by_default && orc.mindless && !orc.always_hostile && orc.m2_race.is_none()
    );
}

#[test]
fn a_patch_of_no_such_field_leaves_vanilla_as_it_is() {
    let rs = build("[[monster]]\nname = \"hill orc\"\nac = 3\n");
    let vanilla = Ruleset::vanilla();
    let mut orc = rs.monster("hill orc").unwrap().clone();
    let model = vanilla.monster("hill orc").unwrap();
    assert_eq!(orc.ac, 3);
    orc.ac = model.ac;
    assert_eq!(&orc, model);
}

#[test]
fn contradicting_fields_are_an_error_that_names_both() {
    let e = error_of(
        "[[monster]]\nname = \"hill orc\"\nflags = [\"hostile\"]\nalways_hostile = false\n",
    );
    assert!(
        e.contains("hill orc") && e.contains("flags") && e.contains("always_hostile"),
        "{e}"
    );
    let e = error_of("[[monster]]\nname = \"hill orc\"\nflags = []\nmindless = true\n");
    assert!(e.contains("flags") && e.contains("mindless"), "{e}");
    let e = error_of(
        "[[monster]]\nname = \"hill orc\"\nintrinsics = { fire_resistance = true }\nresists = [\"cold\"]\n",
    );
    assert!(
        e.contains("intrinsics") && e.contains("resists") && e.contains("hill orc"),
        "{e}"
    );
    let e = error_of("[[monster]]\nname = \"hill orc\"\ngen_flags = []\nis_unique = true\n");
    assert!(e.contains("gen_flags") && e.contains("is_unique"), "{e}");
    let e = error_of("[[monster]]\nname = \"hill orc\"\nflags = [\"orc\"]\nm2_race = \"Human\"\n");
    assert!(e.contains("flags") && e.contains("m2_race"), "{e}");
    let e = error_of("[[monster]]\nname = \"hill orc\"\nis_human = false\nm2_race = \"Human\"\n");
    assert!(e.contains("is_human") && e.contains("m2_race"), "{e}");
    // two fields that agree are no error
    build("[[monster]]\nname = \"hill orc\"\nflags = [\"hostile\"]\nalways_hostile = true\n");
}

#[test]
fn a_pack_sets_mr_resists_conveys_and_color_in_words() {
    let rs = build(
        "[[monster]]\nname = \"hill orc\"\nmr = 50\nresists = [\"fire\", \"magbreath\"]\nconveys = [\"cold\"]\ncolor = \"bright_blue\"\n",
    );
    let orc = rs.monster_by_id(MonsterSpeciesId::HILL_ORC).unwrap();
    assert_eq!(orc.mr, 50);
    assert_eq!(orc.resists, MResist(MResist::FIRE.0 | MResist::MAGBREATH.0));
    assert!(orc.intrinsics.fire_resistance);
    assert_eq!(orc.conveys, MResist::COLD);
    assert_eq!(orc.color, 12);
    // a new species
    let rs = build(&format!(
        "{NEW_WOLF}mr = 70\nresists = [\"fire\", \"stone\"]\nconveys = [\"fire\"]\ncolor = \"red\"\n"
    ));
    let wolf = rs.monster("pack wolf").unwrap();
    assert_eq!((wolf.mr, wolf.color, wolf.conveys), (70, 1, MResist::FIRE));
    assert_eq!(wolf.resists, MResist(MResist::FIRE.0 | MResist::STONE.0));
    // a name that C has not
    for bad in [
        "resists = [\"fyre\"]",
        "conveys = [\"x\"]",
        "color = \"pink\"",
    ] {
        let e = error_of(&format!("[[monster]]\nname = \"hill orc\"\n{bad}\n"));
        assert!(e.contains("hill orc"), "{e}");
    }
    assert!(build_from_files(&pack_with("[[monster]]\nname = \"hill orc\"\nmr = 300\n")).is_err());
}

#[test]
fn the_names_of_resistances_and_colours_are_c_s() {
    use nethacked_pack::species::*;
    assert_eq!(RESIST_NAMES.len(), 15);
    assert!(RESIST_NAMES.iter().fold(0, |a, (_, b)| a | b.0) == 0x7fff);
    let toml = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/nethack-5.0/colors.toml"),
    )
    .unwrap();
    let ids: Vec<&str> = toml
        .lines()
        .filter_map(|l| l.strip_prefix("id = \""))
        .map(|l| l.trim_end_matches('"'))
        .collect();
    assert_eq!(ids, COLOR_NAMES);
}

/// The species copied from the export under a new name equals its model in every field but the name.
#[test]
fn a_species_copied_from_the_export_under_a_new_name_equals_its_model() {
    let vanilla = Ruleset::vanilla();
    let mut files = vanilla_pack_files();
    let mut monsters: nethacked_pack::MonstersToml =
        toml::from_str(&files.0["monsters.toml"]).unwrap();
    for m in &mut monsters.monster {
        m.new = true;
        m.name = format!("copy of {}", m.name);
    }
    files
        .0
        .insert("monsters.toml".into(), toml::to_string(&monsters).unwrap());
    let (pack, _) = build_from_files(&files).unwrap();
    let mut checked = 0;
    for model in &vanilla.monsters {
        let mut copy: MonsterDef = pack
            .ruleset
            .monster(&format!("copy of {}", model.name))
            .unwrap_or_else(|| panic!("no copy of {}", model.name))
            .clone();
        copy.name = model.name.clone();
        copy.id = model.id;
        assert_eq!(&copy, model, "{}", model.name);
        checked += 1;
    }
    assert_eq!(checked, vanilla.monsters.len());
    // and the export itself still gives vanilla back
    let (again, _) = build_from_files(&vanilla_pack_files()).unwrap();
    for model in &vanilla.monsters {
        assert_eq!(again.ruleset.monster(&model.name).unwrap(), model);
    }
}

/// The example of docs/rule-packs.md builds, and says what the text says.
#[test]
fn the_example_of_the_guide_builds() {
    let guide = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/rule-packs.md"),
    )
    .unwrap();
    let marker = guide
        .find("<!-- test: species_facts.rs builds the block below -->")
        .expect("the marker");
    let block = &guide[marker..];
    let start = block.find("```toml\n").unwrap() + "```toml\n".len();
    let block = &block[start..];
    let example = &block[..block.find("```").unwrap()];
    let rs = build(example);
    let wolf = rs.monster("ember wolf").unwrap();
    assert!(mondata::always_hostile(wolf) && mondata::nohands(wolf));
    assert_eq!((wolf.mr, wolf.color), (20, 9));
    assert_eq!((wolf.resists, wolf.conveys), (MResist::FIRE, MResist::FIRE));
    let dragon = rs.monster_by_id(MonsterSpeciesId::RED_DRAGON).unwrap();
    assert!(!dragon.resists.intersects(MResist::FIRE));
}

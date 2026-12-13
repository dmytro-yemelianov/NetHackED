//! M5a X0: the words `mflags1..3` follow the text flags of a pack, also after the pack is saved and loaded.

use nethacked_data::mondata::nohands;
use nethacked_data::monsters::MonsterSpeciesId;
use nethacked_pack::{build_from_files, load_nhpack_bytes, nhpack_to_bytes, vanilla_pack_files};

#[test]
fn a_patch_that_adds_nohands_changes_nohands_before_and_after_a_load() {
    let mut files = vanilla_pack_files();
    files.0.insert(
        "monsters.toml".into(),
        "[[monster]]\nname = \"hill orc\"\nflags = [\"nohands\", \"hostile\"]\n".into(),
    );
    let (pack, _) = build_from_files(&files).unwrap();
    let orc = pack
        .ruleset
        .monster_by_id(MonsterSpeciesId::HILL_ORC)
        .unwrap();
    assert!(nohands(orc));
    assert_eq!(orc.mr, 0);
    let (loaded, _, _) = load_nhpack_bytes(&nhpack_to_bytes(&pack)).unwrap();
    let orc = loaded.monster_by_id(MonsterSpeciesId::HILL_ORC).unwrap();
    assert!(nohands(orc), "the words come back with the load");
    // an unpatched species is as C has it
    let jackal = loaded.monster_by_id(MonsterSpeciesId::JACKAL).unwrap();
    assert!(nohands(jackal));
    let dwarf = loaded.monster_by_id(MonsterSpeciesId::DWARF).unwrap();
    assert!(!nohands(dwarf));
}

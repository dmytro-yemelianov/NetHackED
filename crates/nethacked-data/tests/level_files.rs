//! The compiled-in level files are the C tree's, byte for byte, when the tree is there.

use std::path::PathBuf;

use nethacked_data::level_files::LEVEL_FILES;

#[test]
fn every_level_file_keeps_its_licence_and_matches_the_c_tree() {
    let env = std::env::var_os("NETHACK_SRC").map(PathBuf::from);
    let link = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../NetHack-5.0.0");
    let dat = env.unwrap_or(link).join("dat");
    for (name, text) in LEVEL_FILES {
        assert!(
            text.contains("NetHack may be freely redistributed"),
            "{name} lost its licence notice"
        );
        if dat.is_dir() {
            assert_eq!(
                std::fs::read_to_string(dat.join(name)).unwrap(),
                text,
                "{name}"
            );
        }
    }
    assert!(LEVEL_FILES.is_sorted_by_key(|(name, _)| name));
}

//! Where C's `dat` directory is, when there is one.

use std::path::{Path, PathBuf};

pub fn dat_dir() -> Option<PathBuf> {
    let root = std::env::var_os("NETHACK_SRC").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../NetHack-5.0.0"),
        PathBuf::from,
    );
    let dat = root.join("dat");
    dat.join("nhlib.lua").is_file().then_some(dat)
}

pub fn lua_files(dat: &Path) -> Vec<String> {
    let mut files: Vec<String> = std::fs::read_dir(dat)
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".lua"))
        .collect();
    files.sort();
    files
}

#[allow(dead_code)]
pub mod fake;

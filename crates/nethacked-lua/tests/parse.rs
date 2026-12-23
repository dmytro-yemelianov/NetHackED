//! Every level file of C's tree parses. CI has no C tree: the test then prints
//! that it skipped.

mod common;

use nethacked_lua::Lua;

#[test]
fn every_c_lua_file_parses() {
    let Some(dat) = common::dat_dir() else {
        println!("skipped: no NetHack dat directory (set NETHACK_SRC)");
        return;
    };
    let files = common::lua_files(&dat);
    assert!(files.len() >= 131, "only {} files", files.len());
    let mut lua = Lua::<()>::new();
    let mut failed = Vec::new();
    for name in &files {
        let source = std::fs::read(dat.join(name)).unwrap();
        if let Err(e) = lua.load(name, &source) {
            failed.push(e.message);
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

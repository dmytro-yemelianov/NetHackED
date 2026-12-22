//! The host interface: nhlib.lua and then each file of C's dat directory run
//! over a fake host to their end, and the log of the host's calls is the one
//! the installed `lua` made with the same fake host (`tests/host/levels.txt`,
//! the line count and a hash of each log). `NHLUA_DUMP=dir` writes the logs.
//! CI has no C tree: the test then prints that it skipped.

mod common;

use std::path::Path;

use common::fake::{new_state, Host};
use nethacked_lua::{Error, Lua, Value};

fn run(lua: &mut Lua<Host>, host: &mut Host, dat: &Path, name: &str) -> Result<(), Error> {
    let source = std::fs::read(dat.join(name)).unwrap();
    lua.exec(host, name, &source).map(drop)
}

fn call(lua: &mut Lua<Host>, host: &mut Host, f: &Value, args: Vec<Value>) -> Result<(), Error> {
    lua.call(host, f, args).map(drop)
}

/// The `i`th entry's `contents` of the global list `name`.
fn contents(lua: &Lua<Host>, name: &str, i: i64) -> Value {
    let entry = lua.get(&lua.global(name), &Value::Int(i));
    lua.get(&entry, &Value::str("contents"))
}

/// What C calls in the files that only define things.
fn drive(lua: &mut Lua<Host>, host: &mut Host, name: &str) -> Result<(), Error> {
    match name {
        "themerms.lua" => {
            let pre = lua.global("pre_themerooms_generate");
            call(lua, host, &pre, Vec::new())?;
            let generate = lua.global("themerooms_generate");
            for _ in 0..40 {
                call(lua, host, &generate, Vec::new())?;
            }
            for i in 1..=lua.len(&lua.global("themeroom_fills")) {
                let room = common::fake::fill_room(lua, host);
                let f = contents(lua, "themeroom_fills", i);
                call(lua, host, &f, vec![room])?;
            }
            for i in 1..=lua.len(&lua.global("themerooms")) {
                let f = contents(lua, "themerooms", i);
                call(lua, host, &f, Vec::new())?;
            }
            let post = lua.global("post_level_generate");
            call(lua, host, &post, Vec::new())?;
        }
        "dungeon.lua" => common::fake::record_global(lua, host, "dungeon", "dungeon"),
        "quest.lua" => common::fake::record_global(lua, host, "questtext", "questtext"),
        _ => {}
    }
    Ok(())
}

/// The log of one file, and the error that stopped it.
pub fn log_of(dat: &Path, name: &str) -> (Vec<String>, Option<Error>) {
    let (mut lua, mut host) = new_state();
    lua.set_step_limit(10_000_000);
    let mut go = || {
        run(&mut lua, &mut host, dat, "nhlib.lua")?;
        if name != "nhlib.lua" {
            run(&mut lua, &mut host, dat, name)?;
        }
        drive(&mut lua, &mut host, name)
    };
    let failed = go().err();
    if let Some(e) = &failed {
        host.log.push(format!("error: {e}"));
    }
    (host.log, failed)
}

fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[test]
fn every_file_runs_and_logs_as_the_reference_does() {
    let Some(dat) = common::dat_dir() else {
        println!("skipped: no NetHack dat directory (set NETHACK_SRC)");
        return;
    };
    let want = include_str!("host/levels.txt");
    let dump = std::env::var_os("NHLUA_DUMP");
    let mut wrong = Vec::new();
    let files = common::lua_files(&dat);
    assert_eq!(files.len(), want.lines().count(), "number of files");
    for (name, line) in files.iter().zip(want.lines()) {
        let (log, failed) = log_of(&dat, name);
        let text = log.join("\n") + "\n";
        if let Some(dir) = &dump {
            std::fs::write(Path::new(dir).join(format!("{name}.log")), &text).unwrap();
        }
        let got = format!("{name} {} {:016x}", log.len(), hash(&text));
        if got != line || failed.is_some() {
            wrong.push(format!("got {got}, want {line}, {failed:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} files: {wrong:#?}", wrong.len());
}

/// A measurement, printed: `cargo test -p nethacked-lua --release --test host
/// time_of -- --nocapture`
#[test]
fn time_of_themerms_and_hellfill() {
    let Some(dat) = common::dat_dir() else {
        println!("skipped: no NetHack dat directory (set NETHACK_SRC)");
        return;
    };
    const RUNS: u32 = 20;
    for name in ["themerms.lua", "hellfill.lua"] {
        let source = std::fs::read(dat.join(name)).unwrap();
        let start = std::time::Instant::now();
        for _ in 0..RUNS {
            Lua::<Host>::new().load(name, &source).unwrap();
        }
        let parse = start.elapsed() / RUNS;
        let start = std::time::Instant::now();
        for _ in 0..RUNS {
            assert!(log_of(&dat, name).1.is_none());
        }
        println!(
            "{name}: parse {parse:?}, state + nhlib + parse + run + log {:?}",
            start.elapsed() / RUNS
        );
    }
}

//! The language against the reference: each script under `tests/lua/` must
//! print what the installed `lua` printed (`scripts/make_reference.sh`).

use std::path::PathBuf;

use nethacked_lua::{Error, Lua, Value};

fn print(lua: &mut Lua<Vec<u8>>, out: &mut Vec<u8>, args: Vec<Value>) -> Result<Vec<Value>, Error> {
    for (i, v) in args.iter().enumerate() {
        if i > 0 {
            out.push(b'\t');
        }
        let s = lua.tostring(out, v)?;
        out.extend(s);
    }
    out.push(b'\n');
    Ok(Vec::new())
}

fn run(name: &str) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/lua");
    let source = std::fs::read(dir.join(format!("{name}.lua"))).unwrap();
    let want = std::fs::read_to_string(dir.join(format!("{name}.out"))).unwrap();
    let mut lua = Lua::<Vec<u8>>::new();
    let f = lua.function(print);
    lua.set_global("print", f);
    let mut out = Vec::new();
    lua.exec(&mut out, &format!("{name}.lua"), &source)
        .unwrap_or_else(|e| panic!("{e}"));
    let got = String::from_utf8_lossy(&out);
    for (i, (g, w)) in got.lines().zip(want.lines()).enumerate() {
        assert_eq!(g, w, "{name}.out line {}", i + 1);
    }
    assert_eq!(got.lines().count(), want.lines().count(), "{name}: length");
}

macro_rules! scripts {
    ($($name:ident),*) => {
        $(#[test]
        fn $name() {
            run(stringify!($name));
        })*
    };
}

scripts!(order, numbers, closures, tables, control, strings, errors, meta);

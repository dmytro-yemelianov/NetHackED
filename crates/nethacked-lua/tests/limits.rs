//! The limits: no source overflows a thread's stack or runs for ever.

use nethacked_lua::{Error, Lua, Value};

fn call_host(lua: &mut Lua<()>, host: &mut (), args: Vec<Value>) -> Result<Vec<Value>, Error> {
    let f = args.first().cloned().unwrap_or_default();
    lua.call(host, &f, Vec::new())
}

fn run(source: &str, steps: u64) -> Result<Vec<Value>, Error> {
    let mut lua = Lua::<()>::new();
    lua.set_step_limit(steps);
    let f = lua.function(call_host);
    lua.set_global("back", f);
    lua.exec(&mut (), "t.lua", source.as_bytes())
}

/// Runs on a thread with the given stack: an overflow would end the process.
fn on_stack<T: Send>(bytes: usize, f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| {
        let t = std::thread::Builder::new().stack_size(bytes);
        t.spawn_scoped(s, f).unwrap().join().unwrap()
    })
}

/// The stack of the wasm build, the smallest a host gives the crate. The
/// tallest shapes below need up to 895 KiB of it in a debug build (aarch64).
const STACK: usize = 1 << 20;

fn fails(source: &str, message: &str) {
    let got = on_stack(STACK, || run(source, 10_000_000).map(drop));
    let e = got.expect_err(source).message;
    assert!(e.contains(message), "{source}: {e}");
}

#[test]
fn endless_recursion_is_a_stack_overflow() {
    let bodies = [
        "local function f() return f() end f()",
        "local function f() return 1 + (2 * (3 - f())) end f()",
        "local function f() local t = {{{{ f() }}}} end f()",
        "local function f() if true then while true do for i = 1, 2 do f() end end end end f()",
        "local function f() return pcall(f) end f() error('done')",
        "local function f() back(f) end f()",
        "local t = setmetatable({}, {__index = function(t, k) return t[k] end}) return t.x",
        "local m = {} m.__add = function(a, b) return a + b end local a = setmetatable({}, m) return a + a",
        "local m = {} m.__tostring = function(a) return tostring(a) end return tostring(setmetatable({}, m))",
        "local m = {} m.__call = function(a) return a() end setmetatable({}, m)()",
    ];
    for body in bodies {
        let message = if body.contains("'done'") {
            "done"
        } else {
            "stack overflow"
        };
        fails(body, message);
    }
    // The tallest bodies the parser takes: the most stack per unit of weight.
    for (open, close) in [("{", "}"), ("tostring(", ")")] {
        let (open, close) = (open.repeat(150), close.repeat(150));
        let body = format!("local function f() return {open}f(){close} end f()");
        fails(&body, "stack overflow");
    }
}

#[test]
fn deep_syntax_is_refused() {
    let n = 100_000;
    let chains = [
        format!("return {}1{}", "(".repeat(n), ")".repeat(n)),
        format!("return {}1{}", "{".repeat(n), "}".repeat(n)),
        format!("return 1{}", "+1".repeat(n)),
        format!("return 1{}", " .. 1".repeat(n)),
        format!("return 1{}", "^1".repeat(n)),
        format!("return {}1", "- ".repeat(n)),
        format!("return {}1", "not ".repeat(n)),
        format!("a{} = 1", ".a".repeat(n)),
        format!("a{}", "()".repeat(n)),
        format!("function a{}() end", ".a".repeat(n)),
        format!("{}{}", "do ".repeat(n), "end ".repeat(n)),
        format!("{}{}", "if x then ".repeat(n), "end ".repeat(n)),
        format!("{}{}", "x = function() ".repeat(n), "end ".repeat(n)),
    ];
    for source in &chains {
        fails(source, "too many syntax levels");
    }
}

#[test]
fn the_deepest_syntax_accepted_runs() {
    for n in [50, 150, 190] {
        let sources = [
            format!("return {}1{}", "(".repeat(n), ")".repeat(n)),
            format!("return 1{}", "+1".repeat(n)),
            format!("return {}1{}", "{".repeat(n), "}".repeat(n)),
        ];
        for source in sources {
            let got = on_stack(STACK, || run(&source, 1_000_000).map(drop));
            assert!(got.is_ok(), "{n}: {got:?}");
        }
    }
}

#[test]
fn an_ordinary_recursion_goes_a_hundred_deep() {
    let source = "local function f(n) if n == 0 then return 0 end return 1 + f(n - 1) end
                  return f(100)";
    let got = on_stack(STACK, || run(source, 100_000)).unwrap();
    assert_eq!(got, [Value::Int(100)]);
}

#[test]
fn the_step_limit_stops_every_loop() {
    let loops = [
        "while true do end",
        "repeat until false",
        "for i = 1, math.maxinteger do end",
        "for i = 1.0, 1e300 do end",
        "while true do pcall(function() while true do end end) end",
        "local s = 'x' while true do s = s .. s end",
        "local t = {} while true do t[#t + 1] = string.rep('a', 1000000) end",
        "for k in next, {}, nil do end local function f() end while true do f() end",
        "return string.match(string.rep('a', 5000), '.-.-.-.-b')",
        "return table.unpack({}, 1, 1e9)",
    ];
    for source in loops {
        let got = run(source, 100_000).map(drop);
        assert!(got.is_err(), "{source}");
    }
}

#[test]
fn each_call_from_the_host_gets_the_whole_limit() {
    let mut lua = Lua::<()>::new();
    lua.set_step_limit(1000);
    let f = lua.load("t.lua", b"for i = 1, 300 do end").unwrap();
    for _ in 0..10 {
        lua.call(&mut (), &f, Vec::new()).unwrap();
    }
}

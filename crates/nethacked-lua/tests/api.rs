//! The host's side: values, userdata with operators, callbacks, errors across
//! host functions, several chunks in one state, and collection.

use nethacked_lua::{Error, Lua, Value};

struct Set(Vec<i64>);

#[derive(Default)]
struct Game {
    said: Vec<String>,
    meta: Value,
}

type Ret = Result<Vec<Value>, Error>;

fn set_of(lua: &mut Lua<Game>, game: &mut Game, args: Vec<Value>) -> Ret {
    let items = args.iter().filter_map(Value::as_int).collect();
    Ok(vec![lua.new_userdata(Set(items), &game.meta)])
}

fn union(lua: &mut Lua<Game>, game: &mut Game, args: Vec<Value>) -> Ret {
    let mut all = Vec::new();
    for a in &args {
        let set = lua.userdata::<Set>(a).ok_or_else(|| Error::msg("no set"))?;
        all.extend(&set.0);
    }
    Ok(vec![lua.new_userdata(Set(all), &game.meta)])
}

fn size(lua: &mut Lua<Game>, _: &mut Game, args: Vec<Value>) -> Ret {
    let n = args
        .first()
        .and_then(|a| lua.userdata::<Set>(a))
        .map(|s| s.0.len());
    Ok(vec![Value::Int(n.unwrap_or(0) as i64)])
}

/// `say(text)`; `say(function() end)` calls it and says what it returns.
fn say(lua: &mut Lua<Game>, game: &mut Game, args: Vec<Value>) -> Ret {
    let mut v = args.into_iter().next().unwrap_or_default();
    if matches!(v, Value::Function(_)) {
        v = lua.call(game, &v, Vec::new())?.pop().unwrap_or_default();
    }
    let text = lua.tostring(game, &v)?;
    game.said.push(String::from_utf8_lossy(&text).into_owned());
    Ok(Vec::new())
}

fn state() -> (Lua<Game>, Game) {
    let mut lua = Lua::<Game>::new();
    let methods = lua.new_table();
    lua.register(&methods, "size", size);
    let meta = lua.new_table();
    lua.set(&meta, "__index".into(), methods);
    lua.register(&meta, "__bor", union);
    lua.register(&meta, "__add", union);
    lua.pin(&meta);
    for (name, f) in [("set", set_of as _), ("say", say as _)] {
        let f = lua.function(f);
        lua.set_global(name, f);
    }
    (
        lua,
        Game {
            meta,
            ..Game::default()
        },
    )
}

fn exec(lua: &mut Lua<Game>, game: &mut Game, source: &str) -> Ret {
    lua.exec(game, "t.lua", source.as_bytes())
}

#[test]
fn userdata_have_methods_and_operators() {
    let (mut lua, mut game) = state();
    let out = exec(
        &mut lua,
        &mut game,
        "local a, b = set(1, 2), set(3) return (a | b):size(), (a + b + a):size()",
    );
    assert_eq!(out.unwrap(), [Value::Int(3), Value::Int(5)]);
    let e = exec(&mut lua, &mut game, "return set(1) & set(2)").unwrap_err();
    assert_eq!(
        e.message,
        "t.lua:1: attempt to perform bitwise operation on a userdata value"
    );
}

#[test]
fn chunks_share_globals_and_the_host_calls_them() {
    let (mut lua, mut game) = state();
    exec(
        &mut lua,
        &mut game,
        "count = 0 function twice(x) count = count + 1 return x * 2 end",
    )
    .unwrap();
    let twice = lua.global("twice");
    let out = lua.call(&mut game, &twice, vec![21.into()]).unwrap();
    assert_eq!(out, [Value::Int(42)]);
    exec(
        &mut lua,
        &mut game,
        "say(twice(count)) say(function() return 'inner' end)",
    )
    .unwrap();
    assert_eq!(game.said, ["2", "inner"]);
    assert_eq!(lua.global("count"), Value::Int(2));
    lua.set_global("count", 7.into());
    assert_eq!(
        exec(&mut lua, &mut game, "return count").unwrap(),
        [Value::Int(7)]
    );
}

#[test]
fn errors_carry_a_value_and_a_position_through_host_functions() {
    let (mut lua, mut game) = state();
    let e = exec(
        &mut lua,
        &mut game,
        "\nsay(function()\n  error('bad')\nend)",
    )
    .unwrap_err();
    assert_eq!(e.message, "t.lua:3: bad");
    assert_eq!(e.value, Value::str("t.lua:3: bad"));
    let caught = "local ok, e = pcall(say, function() error({ n = 4 }) end) return ok, e.n";
    let out = exec(&mut lua, &mut game, caught).unwrap();
    assert_eq!(out, [Value::Bool(false), Value::Int(4)]);
    // the state still works after errors
    assert!(exec(&mut lua, &mut game, "say('after')").is_ok());
}

#[test]
fn what_is_refused_is_named() {
    let (mut lua, mut game) = state();
    for (source, word) in [
        ("goto there", "goto"),
        ("::there::", "goto"),
        ("local x <const> = 1", "<const>"),
        ("local x <close> = nil", "<close>"),
        ("coroutine.wrap(say)", "coroutine"),
    ] {
        let e = exec(&mut lua, &mut game, source).unwrap_err();
        assert!(e.message.starts_with("t.lua:1: "), "{e}");
        assert!(e.message.contains(word), "{source}: {e}");
    }
}

#[test]
fn collect_frees_garbage_and_keeps_what_is_reached() {
    let (mut lua, mut game) = state();
    let setup = "kept = { {1, 2}, f = (function() local n = 0
                   return function() n = n + 1 return n end end)() }
                 local t = {} t.self = t";
    exec(&mut lua, &mut game, setup).unwrap();
    lua.collect();
    let before = lua.live_objects();
    for _ in 0..50 {
        let garbage = "local a = { {}, set(1) } local x = 1 local function f() return x, f end";
        exec(&mut lua, &mut game, garbage).unwrap();
    }
    assert!(lua.live_objects()[0] > before[0]);
    lua.collect();
    assert_eq!(lua.live_objects(), before);
    let out = exec(
        &mut lua,
        &mut game,
        "return kept.f(), kept[1][2], set(1, 2):size()",
    );
    assert_eq!(out.unwrap(), [Value::Int(1), Value::Int(2), Value::Int(2)]);
}

/// The reference's order is that of its hash; ours is fixed, so it is stated
/// here and not compared with `lua`.
#[test]
fn pairs_visits_the_array_part_and_then_the_keys_as_inserted() {
    let (mut lua, mut game) = state();
    let source = "local t = { x = 1, 'a', y = 2, 'b' } t[10] = 3 t[3] = 'c' t.z = 4
                  t.y = nil t.w = 5 t.y = 6
                  local order = '' for k in pairs(t) do order = order .. k .. ' ' end
                  return order";
    let out = exec(&mut lua, &mut game, source).unwrap();
    assert_eq!(out, [Value::str("1 2 3 x y 10 z w ")]);
}

fn wants(lua: &mut Lua<()>, _: &mut (), args: Vec<Value>) -> Result<Vec<Value>, Error> {
    let field = lua.get(&args[0], &Value::str("n"));
    let n = lua.check_int(Some(&field), Lua::<()>::FIELD)?;
    let which = lua.check_option(args.get(1), 2, Some("b"), &["a", "b"])?;
    let line = lua.caller().map_or(0, |(_, line)| line);
    Ok(vec![
        Value::Int(n),
        Value::Int(which as i64),
        Value::Int(line.into()),
    ])
}

#[test]
fn a_host_function_reads_its_arguments_as_c() {
    let mut lua: Lua<()> = Lua::new();
    let globals = lua.globals();
    lua.register(&globals, "wants", wants);
    let ok = lua
        .exec(&mut (), "f", b"\nreturn wants{n = \"0x10\"}")
        .unwrap();
    assert_eq!(ok, [Value::Int(16), Value::Int(1), Value::Int(2)]);
    for (call, error) in [
        (
            "wants{}",
            "f:1: bad argument #-1 to 'wants' (number expected, got nil)",
        ),
        (
            "wants{n = 1.5}",
            "f:1: bad argument #-1 to 'wants' (number has no integer representation)",
        ),
        (
            "wants({n = 1}, \"c\")",
            "f:1: bad argument #2 to 'wants' (invalid option 'c')",
        ),
    ] {
        let e = lua.exec(&mut (), "f", call.as_bytes()).unwrap_err();
        assert_eq!(e.message, error);
    }
}

/// `obj:read()`: reads a field of the table `obj`, as `lspo` code does.
fn read(lua: &mut Lua<()>, _: &mut (), _: Vec<Value>) -> Result<Vec<Value>, Error> {
    Err(lua.type_error(None, Lua::<()>::FIELD, "number"))
}

#[test]
fn an_index_from_the_top_drops_by_one_too_in_a_method_call() {
    let mut lua = Lua::<()>::new();
    let obj = lua.new_table();
    lua.register(&obj, "read", read);
    lua.set_global("obj", obj);
    let e = lua.exec(&mut (), "t.lua", b"obj:read()").unwrap_err();
    let want = "bad argument #-2 to 'read' (number expected, got no value)";
    assert_eq!(e.message, format!("t.lua:1: {want}"));
    let e = lua.exec(&mut (), "t.lua", b"obj.read(obj)").unwrap_err();
    assert!(e.message.contains("bad argument #-1 "), "{e}");
}

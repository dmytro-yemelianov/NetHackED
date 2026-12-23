//! A fake `nh`, `des`, `selection`, `obj` and `u` that log their calls. Its
//! twin in Lua is `tests/host/reference_levels.lua`.

mod show;

use nethacked_lua::{Error, HostFn, Lua, Value};

pub type Ret = Result<Vec<Value>, Error>;

#[derive(Default)]
pub struct Host {
    pub log: Vec<String>,
    seed: u64,
    ids: u32,
    selection_meta: Value,
    obj_meta: Value,
}

/// A selection or an object: which kind, and its number in the log.
pub struct Handle {
    kind: &'static str,
    id: u32,
}

impl Host {
    fn rnd(&mut self, n: i64) -> i64 {
        self.seed = (self.seed * 1_103_515_245 + 12_345) % 2_147_483_648;
        (self.seed >> 16) as i64 % n
    }

    fn record(&mut self, lua: &Lua<Host>, name: &str, args: &[Value]) {
        let parts: Vec<String> = args.iter().map(|a| show::show(lua, a)).collect();
        self.log.push(format!("{name}({})", parts.join(",")));
    }

    fn handle(&mut self, lua: &mut Lua<Host>, kind: &'static str) -> Value {
        self.ids += 1;
        let meta = if kind == "sel" {
            &self.selection_meta
        } else {
            &self.obj_meta
        };
        lua.new_userdata(Handle { kind, id: self.ids }, meta)
    }

    fn point(&mut self) -> (i64, i64) {
        let x = self.rnd(60) + 1;
        (x, self.rnd(18) + 1)
    }
}

fn record_table(lua: &mut Lua<Host>, fields: &[(&str, Value)]) -> Value {
    let t = lua.new_table();
    for (k, v) in fields {
        lua.set(&t, Value::str(k), v.clone());
    }
    t
}

fn room(lua: &mut Lua<Host>, host: &mut Host, args: &Value) -> Value {
    let size = |k: &str, d: i64| match lua.get(args, &Value::str(k)) {
        Value::Nil => Value::Int(d),
        v => v,
    };
    let (w, h) = (size("w", 7), size("h", 5));
    let lit = Value::Bool(host.rnd(2) == 1);
    let region = [("x1", 3), ("y1", 2), ("x2", 9), ("y2", 6)].map(|(k, v)| (k, Value::Int(v)));
    let region = record_table(lua, &region);
    record_table(
        lua,
        &[
            ("width", w),
            ("height", h),
            ("lit", lit),
            ("region", region),
        ],
    )
}

fn des_call(lua: &mut Lua<Host>, host: &mut Host, name: &str, args: Vec<Value>) -> Ret {
    host.record(lua, &format!("des.{name}"), &args);
    let result = match name {
        "object" => host.handle(lua, "obj"),
        "map" => host.handle(lua, "sel"),
        _ => Value::Nil,
    };
    let out = match name {
        "object" | "map" => vec![result.clone()],
        _ => vec![Value::Nil],
    };
    let first = args.into_iter().next().unwrap_or_default();
    if matches!(first, Value::Table(_)) {
        let contents = lua.get(&first, &Value::str("contents"));
        if matches!(contents, Value::Function(_)) {
            let arg = if name == "object" {
                result
            } else {
                room(lua, host, &first)
            };
            lua.call(host, &contents, vec![arg])?;
        }
        let inventory = lua.get(&first, &Value::str("inventory"));
        if matches!(inventory, Value::Function(_)) {
            lua.call(host, &inventory, Vec::new())?;
        }
    }
    Ok(out)
}

fn nh_call(lua: &mut Lua<Host>, host: &mut Host, name: &str, args: Vec<Value>) -> Ret {
    host.record(lua, &format!("nh.{name}"), &args);
    let a = args.first().cloned().unwrap_or_default();
    let int = |v: &Value| v.as_int().ok_or_else(|| Error::msg("integer expected"));
    Ok(vec![match name {
        "rn2" => Value::Int(host.rnd(int(&a)?)),
        "random" => match args.get(1) {
            Some(b) => Value::Int(int(&a)? + host.rnd(int(b)?)),
            None => Value::Int(host.rnd(int(&a)?)),
        },
        "level_difficulty" => Value::Int(12),
        "is_genocided" => Value::Bool(false),
        "eckey" => {
            let mut key = b"#".to_vec();
            key.extend_from_slice(a.as_bytes().unwrap_or_default());
            Value::str(key)
        }
        "dnum_name" => Value::str("dungeon"),
        "dump_fmtstr" => a,
        _ => return Ok(Vec::new()),
    }])
}

fn selection_call(lua: &mut Lua<Host>, host: &mut Host, name: &str, args: Vec<Value>) -> Ret {
    host.record(lua, &format!("selection.{name}"), &args);
    Ok(vec![match name {
        "numpoints" => Value::Int(host.rnd(20) + 1),
        "rndcoord" => {
            let (x, y) = host.point();
            record_table(lua, &[("x", x.into()), ("y", y.into())])
        }
        "bounds" => {
            let (lx, ly) = (host.rnd(10), host.rnd(5));
            let hx = 40 + host.rnd(10);
            let hy = 10 + host.rnd(5);
            let fields = [("lx", lx), ("ly", ly), ("hx", hx), ("hy", hy)];
            record_table(lua, &fields.map(|(k, v)| (k, v.into())))
        }
        "get" => Value::Bool(true),
        "iterate" => {
            let f = args.get(1).cloned().unwrap_or_default();
            for _ in 0..2 {
                let (x, y) = host.point();
                lua.call(host, &f, vec![x.into(), y.into()])?;
            }
            return Ok(Vec::new());
        }
        _ => host.handle(lua, "sel"),
    }])
}

fn obj_call(lua: &mut Lua<Host>, host: &mut Host, name: &str, args: Vec<Value>) -> Ret {
    host.record(lua, &format!("obj.{name}"), &args);
    Ok(vec![match name {
        "new" => host.handle(lua, "obj"),
        "class" => {
            let material = if host.rnd(3) == 0 { "glass" } else { "iron" };
            record_table(lua, &[("material", material.into())])
        }
        "totable" => {
            let (x, y) = host.point();
            record_table(lua, &[("ox", x.into()), ("oy", y.into())])
        }
        _ => return Ok(Vec::new()),
    }])
}

fn operator(lua: &mut Lua<Host>, host: &mut Host, name: &str, mut args: Vec<Value>) -> Ret {
    if matches!(name, "__unm" | "__bnot") {
        args.truncate(1);
    }
    host.record(lua, &format!("selection.{name}"), &args);
    Ok(vec![host.handle(lua, "sel")])
}

/// One host function per name, each knowing its name.
macro_rules! named {
    ($handler:ident: $($name:ident)*) => {{
        let list: &[(&str, HostFn<Host>)] = &[$({
            fn f(lua: &mut Lua<Host>, host: &mut Host, args: Vec<Value>) -> Ret {
                $handler(lua, host, stringify!($name), args)
            }
            (stringify!($name), f)
        }),*];
        list
    }};
}

fn library(lua: &mut Lua<Host>, name: &str, fns: &[(&str, HostFn<Host>)]) -> Value {
    let table = lua.new_table();
    for &(n, f) in fns {
        lua.register(&table, n, f);
    }
    lua.set_global(name, table.clone());
    table
}

fn metatable(lua: &mut Lua<Host>, name: &str, methods: Value) -> Value {
    let meta = record_table(lua, &[("__index", methods), ("__name", name.into())]);
    lua.pin(&meta);
    meta
}

fn globals(lua: &mut Lua<Host>) {
    let nhc = record_table(lua, &[("COLNO", 80.into()), ("ROWNO", 21.into())]);
    lua.set_global("nhc", nhc);
    let numbers = [
        ("depth", 20),
        ("dnum", 0),
        ("dlevel", 3),
        ("moves", 100),
        ("uhunger", 900),
        ("ux", 10),
        ("uy", 10),
        ("uhave_amulet", 0),
        ("uenmax", 20),
    ];
    let u = record_table(lua, &numbers.map(|(k, v)| (k, v.into())));
    lua.set(&u, Value::str("role"), "Tourist".into());
    lua.set(&u, Value::str("invocation_level"), false.into());
    lua.set_global("u", u);
}

/// The room a themed fill is given.
pub fn fill_room(lua: &mut Lua<Host>, host: &mut Host) -> Value {
    room(lua, host, &Value::Nil)
}

/// Logs a global, for the files that only hold data.
pub fn record_global(lua: &Lua<Host>, host: &mut Host, label: &str, name: &str) {
    let v = lua.global(name);
    host.record(lua, label, &[v]);
}

/// A state with the fake host's tables, and the host with its counters.
pub fn new_state() -> (Lua<Host>, Host) {
    let mut lua = Lua::<Host>::new();
    let mut host = Host {
        seed: 1,
        ..Host::default()
    };
    let des = named!(des_call: altar door drawbridge engraving exclusion feature gas_cloud gold
        ladder level_flags level_init levregion map mazewalk message monster non_diggable
        non_passwall object random_corridors region replace_terrain room stair teleport_region
        terrain trap wallify);
    library(&mut lua, "des", des);
    let nh = named!(nh_call: rn2 random level_difficulty debug_themerm is_genocided eckey pline
        impossible callback gamestate parse_config start_timer_at text dnum_name dump_fmtstr);
    library(&mut lua, "nh", nh);
    let selection = named!(selection_call: area bounds circle clone ellipse fillrect
        filter_mapchar floodfill get grow iterate line match negate new numpoints percentage
        randline rect rndcoord room set);
    // `match` is a Rust keyword: `stringify!` still gives its name
    let selection = library(&mut lua, "selection", selection);
    host.selection_meta = metatable(&mut lua, "selection", selection);
    let operators = named!(operator: __add __band __bor __bxor __bnot __sub __unm);
    for &(n, f) in operators {
        lua.register(&host.selection_meta.clone(), n, f);
    }
    let obj = named!(obj_call: addcontent class new placeobj start_timer stop_timer totable);
    let obj = library(&mut lua, "obj", obj);
    host.obj_meta = metatable(&mut lua, "obj", obj);
    globals(&mut lua);
    (lua, host)
}

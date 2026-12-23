//! C `nhlsel.c`: the global `selection` of the level files, its methods and operators.
//!
//! A function takes C's stack for its arguments: it pushes and drops values as C does, and its
//! result is the top. The shapes are in `lua_shape`, the operators in `lua_ops`.

use nethacked_lua::{Error, Value};

use super::{lua_ops, lua_shape, Selection};
use crate::splev::lua::args::{nhl_add_table_entry_int, nhl_error};
use crate::splev::lua::coord::{sp_coord_pack, sp_coord_pack_random};
use crate::splev::lua::des::{register_global, HostFns};
use crate::splev::lua::location::ANY_LOC;
use crate::splev::lua::mapchr::{check_mapchr, INVALID_TYPE};
use crate::splev::lua::{nhl_get_xy_params, State};
use crate::world::{NhRect, SimulationWorld};

pub(super) type Ret = Result<Vec<Value>, Error>;

const L_SELECTION_METHODS: HostFns = &[
    ("new", l_selection_new),
    ("clone", l_selection_clone),
    ("get", l_selection_getpoint),
    ("set", l_selection_setpoint),
    ("numpoints", l_selection_numpoints),
    ("negate", lua_ops::l_selection_not),
    ("percentage", l_selection_filter_percent),
    ("rndcoord", l_selection_rndcoord),
    ("filter_mapchar", l_selection_filter_mapchar),
    ("iterate", l_selection_iterate),
    ("bounds", l_selection_getbounds),
    ("room", l_selection_room),
    ("describe_size", l_selection_size_description),
];

/// The selection that is argument `index`, counted from 1. A caller that clones it to walk it
/// with `selection_iterate` calls its `selection_recalc_bounds` first.
// C: nhlsel.c l_selection_check
pub fn l_selection_check<'a>(
    lua: &'a mut State,
    args: &[Value],
    index: usize,
) -> Result<&'a mut Selection, Error> {
    let v = args.get(index - 1);
    let n = index as i32;
    if !matches!(v, Some(Value::Userdata(_))) {
        return Err(lua.type_error(v, n, "userdata"));
    }
    if v.and_then(|v| lua.userdata::<Selection>(v)).is_none() {
        return Err(lua.type_error(v, n, "selection"));
    }
    let sel = v.and_then(|v| lua.userdata_mut::<Selection>(v));
    sel.ok_or_else(|| Error::msg("Selection error"))
}

/// The selection of a file at `args`' `n`, to be walked while the world changes. C walks the
/// file's own value, which leaves its bounds right (`selection_iterate`, `selection_getbounds`);
/// what the file does with it later reads them.
pub fn l_selection_walked(lua: &mut State, args: &[Value], n: usize) -> Result<Selection, Error> {
    let sel = l_selection_check(lua, args, n)?;
    sel.selection_recalc_bounds();
    Ok(sel.selection_clone())
}

/// C frees the squares when the value is collected; here the interpreter does, and this is what
/// a file gets that calls `__gc` itself.
// C: nhlsel.c l_selection_gc
fn l_selection_gc(lua: &mut State, _world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    *l_selection_check(lua, &args, 1)? = Selection::default();
    Ok(Vec::new())
}

/// An empty selection as a value.
// C: nhlsel.c l_selection_push_new
pub(super) fn l_selection_push_new(lua: &mut State) -> Value {
    push(lua, Selection::selection_new())
}

fn push(lua: &mut State, sel: Selection) -> Value {
    let meta = lua.metatable("selection");
    lua.new_userdata(sel, &meta)
}

/// The value C would push.
// C: nhlsel.c l_selection_push_copy
pub fn l_selection_push_copy(lua: &mut State, tmp: &Selection) -> Result<Value, Error> {
    Ok(push(lua, tmp.clone()))
}

/// C's `return 1`: the top of the stack.
pub(super) fn top(stack: Vec<Value>) -> Ret {
    Ok(stack.into_iter().next_back().into_iter().collect())
}

/// `selection.new()`.
// C: nhlsel.c l_selection_new
fn l_selection_new(lua: &mut State, _world: &mut SimulationWorld, _args: Vec<Value>) -> Ret {
    Ok(vec![l_selection_push_new(lua)])
}

/// Pushes a clone of the first value. As in C it is the second value that gets the squares:
/// the clone only when the stack held one value.
// C: nhlsel.c l_selection_clone
pub(super) fn push_clone(lua: &mut State, stack: &mut Vec<Value>) -> Result<(), Error> {
    let sel = l_selection_check(lua, stack, 1)?.selection_clone();
    stack.push(l_selection_push_new(lua));
    *l_selection_check(lua, stack, 2)? = sel;
    Ok(())
}

/// `selection.clone(sel)`.
// C: nhlsel.c l_selection_clone
fn l_selection_clone(lua: &mut State, _world: &mut SimulationWorld, mut args: Vec<Value>) -> Ret {
    push_clone(lua, &mut args)?;
    top(args)
}

/// C `(coordxy) luaL_checkinteger(L, n)`.
pub(super) fn check_coordxy(lua: &State, args: &[Value], n: usize) -> Result<i32, Error> {
    Ok(i32::from(lua.check_int(args.get(n - 1), n as i32)? as i16))
}

/// C `(int) luaL_checkinteger(L, n)`.
pub(super) fn check_integer(lua: &State, args: &[Value], n: usize) -> Result<i32, Error> {
    Ok(lua.check_int(args.get(n - 1), n as i32)? as i32)
}

/// C `(int) luaL_optinteger(L, n, defval)`.
pub(super) fn opt_integer(
    lua: &State,
    args: &[Value],
    n: usize,
    defval: i32,
) -> Result<i32, Error> {
    match args.get(n - 1) {
        None | Some(Value::Nil) => Ok(defval),
        _ => check_integer(lua, args, n),
    }
}

/// The square of a file's `x`, `y`, which may be off the map.
pub(super) fn any_loc(world: &mut SimulationWorld, (x, y): (i32, i32)) -> (i32, i32) {
    let croom = world.coder_croom();
    world.get_location_coord(ANY_LOC, croom, sp_coord_pack(x.into(), y.into()))
}

/// [`any_loc`], where -1, -1 is a square by chance.
fn any_loc_or_random(world: &mut SimulationWorld, at: (i32, i32)) -> (i32, i32) {
    if at != (-1, -1) {
        return any_loc(world, at);
    }
    let croom = world.coder_croom();
    world.get_location_coord(ANY_LOC, croom, sp_coord_pack_random(0))
}

/// `sel:set(x, y)`, `sel:set(x, y, value)`, `sel:set()` for a square by chance,
/// `selection.set(x, y)` for a new one. The selection itself changes.
// C: nhlsel.c l_selection_setpoint
fn l_selection_setpoint(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let (mut at, mut val) = ((-1, -1), 1);
    let sel = match args.len() {
        0 => None,
        1 => Some(args[0].clone()),
        2 => {
            at = (check_coordxy(lua, &args, 1)?, check_coordxy(lua, &args, 2)?);
            Some(l_selection_push_new(lua))
        }
        _ => {
            l_selection_check(lua, &args, 1)?;
            at = (check_coordxy(lua, &args, 2)?, check_coordxy(lua, &args, 3)?);
            val = opt_integer(lua, &args, 4, 1)?;
            Some(args[0].clone())
        }
    };
    let stack: Vec<Value> = sel.into_iter().collect();
    if stack.is_empty() || l_selection_check(lua, &stack, 1)?.map.is_empty() {
        return Err(nhl_error(lua, "Selection setpoint error"));
    }
    let (x, y) = any_loc_or_random(world, at);
    l_selection_check(lua, &stack, 1)?.selection_setpoint(x, y, val);
    Ok(stack)
}

/// `sel:numpoints()`.
// C: nhlsel.c l_selection_numpoints
fn l_selection_numpoints(lua: &mut State, _world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let sel = l_selection_check(lua, &args, 1)?;
    sel.selection_recalc_bounds();
    Ok(vec![Value::Int(sel.by_columns().len() as i64)])
}

/// `sel:get(x, y)`: C gives a float.
// C: nhlsel.c l_selection_getpoint
fn l_selection_getpoint(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    l_selection_check(lua, &args, 1)?;
    let Some((x, y)) = nhl_get_xy_params(lua, &args[1..])? else {
        return Err(nhl_error(lua, "l_selection_getpoint: Incorrect params"));
    };
    let at = (i32::from(x as i16), i32::from(y as i16));
    let (x, y) = any_loc_or_random(world, at);
    let val = l_selection_check(lua, &args, 1)?.selection_getpoint(x, y);
    Ok(vec![Value::Float(val.into())])
}

/// `sel:percentage(50)`.
// C: nhlsel.c l_selection_filter_percent
fn l_selection_filter_percent(
    lua: &mut State,
    world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Ret {
    l_selection_check(lua, &args, 1)?;
    let p = check_integer(lua, &args, 2)?;
    let tmp = l_selection_check(lua, &args, 1)?.selection_filter_percent(world, p);
    Ok(vec![l_selection_push_copy(lua, &tmp)?])
}

/// `sel:rndcoord()`; `sel:rndcoord(1)` takes the square out of the selection. The square is
/// relative to the room or the map; -1, -1 when there is none.
// C: nhlsel.c l_selection_rndcoord
fn l_selection_rndcoord(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    l_selection_check(lua, &args, 1)?;
    let removeit = opt_integer(lua, &args, 2, 0)? != 0;
    let at = l_selection_check(lua, &args, 1)?.selection_rndcoord(world, removeit);
    let (x, y) = match at {
        Some(at) => {
            world.update_croom();
            world.cvt_to_relcoord(at.x as i32, at.y as i32)
        }
        None => (-1, -1),
    };
    let table = lua.new_table();
    nhl_add_table_entry_int(lua, &table, "x", x.into());
    nhl_add_table_entry_int(lua, &table, "y", y.into());
    Ok(vec![table])
}

/// `selection.room()`: the room the file is filling; `selection.room(0)` one by its number.
// C: nhlsel.c l_selection_room
fn l_selection_room(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let croom = match args.as_slice() {
        [i] => {
            let i = lua.check_int(Some(i), State::FIELD)? as i32;
            usize::try_from(i).ok().filter(|i| *i < world.level.nroom)
        }
        _ => None,
    };
    let sel = world.selection_from_mkroom(croom);
    Ok(vec![l_selection_push_copy(lua, &sel)?])
}

/// `sel:bounds()`: squares of the level, not of the map.
// C: nhlsel.c l_selection_getbounds
fn l_selection_getbounds(lua: &mut State, _world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let mut rect = NhRect::default();
    l_selection_check(lua, &args, 1)?.selection_getbounds(&mut rect);
    let table = lua.new_table();
    for (name, value) in [
        ("lx", rect.lx),
        ("ly", rect.ly),
        ("hx", rect.hx),
        ("hy", rect.hy),
    ] {
        nhl_add_table_entry_int(lua, &table, name, value.into());
    }
    Ok(vec![table])
}

/// `sel:filter_mapchar("L")`, `sel:filter_mapchar(".", 1)`.
// C: nhlsel.c l_selection_filter_mapchar
fn l_selection_filter_mapchar(
    lua: &mut State,
    world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Ret {
    l_selection_check(lua, &args, 1)?;
    let mapchr = lua.check_str(args.get(1), 2)?;
    let typ = check_mapchr(&String::from_utf8_lossy(&mapchr));
    let lit = opt_integer(lua, &args, 3, -2)?;
    if typ == INVALID_TYPE {
        return Err(nhl_error(lua, "Erroneous map char"));
    }
    let sel = l_selection_check(lua, &args, 1)?;
    let tmp = sel.selection_filter_mapchar(world, typ.into(), lit);
    Ok(vec![l_selection_push_copy(lua, &tmp)?])
}

/// `sel:iterate(function(x, y) ... end)`: row by row, with coordinates of the room or the map.
/// A mistake of the function ends the walk, and C goes on with the file after telling it. In a
/// build of tests it is the file's mistake.
// C: nhlsel.c l_selection_iterate
fn l_selection_iterate(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let [_, func @ Value::Function(_)] = args.as_slice() else {
        return Err(nhl_error(lua, "wrong parameters"));
    };
    let mut rect = NhRect::default();
    l_selection_check(lua, &args, 1)?.selection_getbounds(&mut rect);
    let (lx, hx) = (rect.lx.max(1).into(), rect.hx.into());
    for (x, y) in (rect.ly.into()..=rect.hy.into()).flat_map(|y| (lx..=hx).map(move |x| (x, y))) {
        // the function may change the selection
        if l_selection_check(lua, &args, 1)?.selection_getpoint(x, y) == 0 {
            continue;
        }
        let (x, y) = world.cvt_to_relcoord(x, y);
        let at = vec![Value::Int(x.into()), Value::Int(y.into())];
        if let Err(error) = lua.call(world, func, at) {
            if cfg!(feature = "oracle") {
                return Err(error);
            }
            let text = format!("Lua error: {error}");
            world.with_events(|_, events| crate::world::say(events, &text));
            break;
        }
    }
    Ok(Vec::new())
}

/// `sel:describe_size()`.
// C: nhlsel.c l_selection_size_description
fn l_selection_size_description(
    lua: &mut State,
    _world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Ret {
    if args.len() != 1 {
        return Err(nhl_error(lua, "wrong parameters"));
    }
    let text = l_selection_check(lua, &args, 1)?.selection_size_description();
    Ok(vec![Value::str(text)])
}

// C: nhlsel.c l_selection_register
pub fn l_selection_register(lua: &mut State) -> Result<(), Error> {
    register_global(lua, "selection", &[L_SELECTION_METHODS, lua_shape::METHODS]);
    let methods = lua.global("selection");
    let meta = lua.new_metatable("selection");
    // a file that asks for the metatable gets the second table, not the one in use
    let fake = lua.new_table();
    for table in [&meta, &fake] {
        lua.register(table, "__gc", l_selection_gc);
        for &(name, f) in lua_ops::META {
            lua.register(table, name, f);
        }
    }
    lua.set(&meta, Value::str("__name"), Value::str("selection"));
    lua.set(&meta, Value::str("__index"), methods);
    lua.set(&meta, Value::str("__metatable"), fake);
    Ok(())
}

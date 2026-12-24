//! C `nhlobj.c`: the objects of the level files, the global `obj` and its methods.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_lua::{Error, Value};
use nethacked_types::Coord;

use super::args::nhl_error;
use super::des::{register_global, HostFns};
use super::{obj_table, obj_timer, State};
use crate::monmove::isok;
use crate::splev::being::{get_table_objclass, get_table_objtype};
use crate::wish::Wished;
use crate::world::SimulationWorld;

type Ret = Result<Vec<Value>, Error>;

/// C `struct _lua_obj`: an object by its id; `None` is C's null pointer. An object that is gone
/// (C's `OBJ_LUAFREE`) is an id the arena does not know.
struct LuaObj(Option<ItemId>);

const L_OBJ_METHODS: HostFns = &[
    ("new", l_obj_new_readobjnam),
    ("isnull", l_obj_isnull),
    ("at", l_obj_at),
    ("next", l_obj_nextobj),
    ("placeobj", l_obj_placeobj),
    ("container", l_obj_container),
    ("contents", l_obj_getcontents),
    ("addcontent", l_obj_add_to_container),
    ("bury", l_obj_bury),
];

// C: nhlobj.c l_obj_register
pub(super) fn l_obj_register(lua: &mut State) {
    let methods = [L_OBJ_METHODS, obj_table::METHODS, obj_timer::METHODS];
    register_global(lua, "obj", &methods);
    let meta = lua.new_metatable("obj");
    let methods = lua.global("obj");
    lua.set(&meta, Value::str("__name"), Value::str("obj"));
    lua.set(&meta, Value::str("__index"), methods);
    // a file sees this table instead of the real one. Its `__gc` is `nhl_done`'s work
    let fake = lua.new_table();
    lua.set(&meta, Value::str("__metatable"), fake);
}

/// The object that is argument `n`, from 1; the error of C when it is none.
// C: nhlobj.c l_obj_check
pub(super) fn l_obj_check(lua: &State, args: &[Value], n: i32) -> Result<Option<ItemId>, Error> {
    let v = args.get(n as usize - 1);
    if !matches!(v, Some(Value::Userdata(_))) {
        return Err(lua.type_error(v, n, "userdata"));
    }
    match v.and_then(|v| lua.userdata::<LuaObj>(v)) {
        Some(lo) => Ok(lo.0),
        None => Err(lua.type_error(v, n, "obj")),
    }
}

/// The object as a value of the file: what a function that gives an object returns. `None` is a
/// value whose `isnull` is true.
// C: nhlobj.c nhl_push_obj
// C: nhlobj.c l_obj_push
pub fn nhl_push_obj(lua: &mut State, world: &mut SimulationWorld, obj: Option<ItemId>) -> Value {
    let held = &mut world.making_mut().lua_objs;
    held.extend(obj.filter(|obj| !held.contains(obj)));
    let meta = lua.metatable("obj");
    lua.new_userdata(LuaObj(obj), &meta)
}

/// The object is another now: it merged with one.
fn set_obj(lua: &mut State, v: Option<&Value>, obj: ItemId) {
    if let Some(lo) = v.and_then(|v| lua.userdata_mut::<LuaObj>(v)) {
        lo.0 = Some(obj);
    }
}

impl SimulationWorld {
    /// C's macro `lobj_is_ok`: there is an object, and it is not gone.
    pub(super) fn lobj_is_ok(&self, obj: Option<ItemId>) -> Option<ItemId> {
        obj.filter(|obj| self.arena.items.contains_key(*obj))
    }

    /// The next object of the list `obj` is on (C `nobj`).
    fn nobj(&self, obj: ItemId) -> Option<ItemId> {
        let ids = |list: Vec<(ItemId, Coord)>| list.into_iter().map(|(id, _)| id).collect();
        let list: Vec<ItemId> = match self.arena.items.get(obj)?.location {
            ItemLocation::Floor(_) => ids(self.fobj()),
            ItemLocation::Buried(_) => ids(self.buriedobjlist()),
            ItemLocation::InContainer(container) => self.arena.items_in_container(container),
            ItemLocation::CarriedBy(who) if who == self.player_id => self.invent(),
            ItemLocation::CarriedBy(who) => self.arena.items_carried_by(who),
            // no level file goes through the objects that migrate
            ItemLocation::Limbo | ItemLocation::Migrating => return None,
        };
        next_of(&list, obj)
    }
}

/// The object after `obj` in a list.
fn next_of(list: &[ItemId], obj: ItemId) -> Option<ItemId> {
    let at = list.iter().position(|o| *o == obj)?;
    list.get(at + 1).copied()
}

/// `box:contents()`: the first object in it.
// C: nhlobj.c l_obj_getcontents
fn l_obj_getcontents(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let Some(obj) = l_obj_check(lua, &args, 1)? else {
        return Err(nhl_error(lua, "l_obj_getcontents: no obj"));
    };
    let first = world.arena.items_in_container(obj).first().copied();
    Ok(vec![nhl_push_obj(lua, world, first)])
}

/// `box:addcontent(obj.new("rock"))`.
// C: nhlobj.c l_obj_add_to_container
fn l_obj_add_to_container(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let container = l_obj_check(lua, &args, 1)?;
    let obj = l_obj_check(lua, &args, 2)?;
    let (Some(obj), Some(container)) = (world.lobj_is_ok(obj), world.lobj_is_ok(container)) else {
        return Ok(Vec::new());
    };
    world.obj_extract_self(obj);
    let otmp = world.add_to_container(container, obj);
    if otmp != obj {
        set_obj(lua, args.get(1), otmp);
    }
    world.set_own_weight(container);
    Ok(Vec::new())
}

/// `u.giveobj(obj.new("rock"))`.
// C: nhlobj.c nhl_obj_u_giveobj
pub(super) fn nhl_obj_u_giveobj(
    lua: &mut State,
    world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Ret {
    let hers = ItemLocation::CarriedBy(world.player_id);
    let obj = l_obj_check(lua, &args, 1)?;
    let Some(obj) = world.lobj_is_ok(obj) else {
        return Ok(Vec::new());
    };
    if world.arena.items[obj].location != hers {
        world.obj_extract_self(obj);
        let otmp = world.with_events(|world, events| world.addinv(obj, events));
        if otmp != obj {
            set_obj(lua, args.first(), otmp);
        }
    }
    Ok(Vec::new())
}

/// `obj.new("rock")` by the words of a wish, or `obj.new({ id = "rock", class = "*" })`.
// C: nhlobj.c l_obj_new_readobjnam
fn l_obj_new_readobjnam(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let obj = match args.as_slice() {
        [Value::Str(name)] => {
            // not modelled: the freer wishes of wizard mode (M8)
            match world.readobjnam(Some(&String::from_utf8_lossy(name)), false) {
                Wished::Object(obj) => Some(obj),
                Wished::Nothing | Wished::Refused | Wished::NoMatch => None,
            }
        }
        [Value::Table(_)] => {
            let id = get_table_objtype(lua, &args)?;
            let class = get_table_objclass(lua, &args)?;
            Some(match id {
                Some(id) => world.mksobj(id, true, false),
                None => world.mkobj(class, false),
            })
        }
        _ => return Err(nhl_error(lua, "l_obj_new_readobjname: Wrong args")),
    };
    Ok(vec![nhl_push_obj(lua, world, obj)])
}

/// `obj.at(x, y)`: the topmost object of a square.
// C: nhlobj.c l_obj_at
fn l_obj_at(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let [x, y] = args.as_slice() else {
        return Err(nhl_error(lua, "l_obj_at: Wrong args"));
    };
    let (x, y) = (lua.check_int(Some(x), 1)?, lua.check_int(Some(y), 2)?);
    let (x, y) = world.cvt_to_abscoord(x as i32, y as i32);
    let top = isok(x, y).and_then(|at| world.arena.items_at_floor(at).first().copied());
    Ok(vec![nhl_push_obj(lua, world, top)])
}

/// `o:placeobj(u.ux, u.uy)`.
// C: nhlobj.c l_obj_placeobj
fn l_obj_placeobj(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let obj = l_obj_check(lua, &args, 1)?;
    if args.len() != 3 {
        return Err(nhl_error(lua, "l_obj_placeobj: Wrong args"));
    }
    let (x, y) = (
        lua.check_int(args.get(1), 2)?,
        lua.check_int(args.get(2), 3)?,
    );
    let (x, y) = world.cvt_to_abscoord(x as i32, y as i32);
    if let Some(obj) = world.lobj_is_ok(obj) {
        // C stops the game on a square off the map; here the file has the mistake
        let Some(at) = isok(x, y) else {
            return Err(nhl_error(lua, "l_obj_placeobj: off map"));
        };
        world.obj_extract_self(obj);
        world.with_events(|world, events| world.place_object_with(obj, at, events));
    }
    Ok(Vec::new())
}

/// `o:next(true)` is the next of the pile, `o:next()` that of the whole list; `obj.next()` the
/// first object of the floor.
// C: nhlobj.c l_obj_nextobj
fn l_obj_nextobj(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let next = match args.as_slice() {
        [] => world.fobj().first().map(|&(obj, _)| obj),
        _ => {
            let Some(obj) = l_obj_check(lua, &args, 1)? else {
                return Ok(args.into_iter().next_back().into_iter().collect());
            };
            let use_nexthere = args.len() == 2 && args[1].truthy();
            let location = world.arena.items.get(obj).map(|item| item.location.clone());
            match location {
                Some(ItemLocation::Floor(at)) if use_nexthere => {
                    next_of(&world.arena.items_at_floor(at), obj)
                }
                _ => world.nobj(obj),
            }
        }
    };
    Ok(vec![nhl_push_obj(lua, world, next)])
}

/// `o:container()`: what it is in.
// C: nhlobj.c l_obj_container
fn l_obj_container(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let obj = l_obj_check(lua, &args, 1)?;
    let item = obj.and_then(|obj| world.arena.items.get(obj));
    let container = item.and_then(|item| match item.location {
        ItemLocation::InContainer(container) => Some(container),
        _ => None,
    });
    Ok(vec![nhl_push_obj(lua, world, container)])
}

/// `o:isnull()`.
// C: nhlobj.c l_obj_isnull
fn l_obj_isnull(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let obj = l_obj_check(lua, &args, 1)?;
    Ok(vec![Value::Bool(world.lobj_is_ok(obj).is_none())])
}

/// `o:bury()` where it lies, or `o:bury(5, 5)`: whether the object is gone.
// C: nhlobj.c l_obj_bury
fn l_obj_bury(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let obj = l_obj_check(lua, &args, 1)?;
    let obj = world.lobj_is_ok(obj);
    let at = match args.as_slice() {
        [_] => match obj.map(|obj| &world.arena.items[obj].location) {
            Some(ItemLocation::Floor(at) | ItemLocation::Buried(at)) => Some(*at),
            _ => None,
        },
        [_, x, y] => {
            let (x, y) = (lua.to_int(Some(x)), lua.to_int(Some(y)));
            let (x, y) = world.cvt_to_abscoord(x as i32, y as i32);
            isok(x, y)
        }
        _ => return Err(nhl_error(lua, "l_obj_bury: Wrong args")),
    };
    let dealloced = match obj.zip(at) {
        Some((obj, at)) => world.bury_from(obj, at, &mut Vec::new()).1,
        None => false,
    };
    Ok(vec![Value::Bool(dealloced)])
}

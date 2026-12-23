//! C `nhlobj.c`: the timers of an object that a file reads and sets (`o:start_timer`).

use nethacked_arena::ItemId;
use nethacked_lua::{Error, Value};

use super::args::nhl_error;
use super::des::HostFns;
use super::nh_timer::nhl_get_timertype;
use super::obj::l_obj_check;
use super::State;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::world::SimulationWorld;

type Ret = Result<Vec<Value>, Error>;

pub(super) const METHODS: HostFns = &[
    ("has_timer", l_obj_timer_has),
    ("peek_timer", l_obj_timer_peek),
    ("stop_timer", l_obj_timer_stop),
    ("start_timer", l_obj_timer_start),
];

/// The object of argument 1 and the timer of argument 2; `None` when there is no such object or
/// no timer of it can be (C `timer_is_obj`, timeout.h).
fn obj_and_timer(
    lua: &State,
    world: &SimulationWorld,
    args: &[Value],
) -> Result<Option<(ItemId, ObjectTimerKind)>, Error> {
    let obj = l_obj_check(lua, args, 1)?;
    let kind = nhl_get_timertype(lua, args, 2)?;
    let kind = kind.filter(|kind| *kind != ObjectTimerKind::MeltIceAway);
    Ok(world.lobj_is_ok(obj).zip(kind))
}

/// `o:has_timer("rot-organic")`.
// C: nhlobj.c l_obj_timer_has
fn l_obj_timer_has(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    if args.len() != 2 {
        return Err(nhl_error(lua, "l_obj_timer_has: Wrong args"));
    }
    let timer = obj_and_timer(lua, world, &args)?;
    let has = timer.is_some_and(|(obj, kind)| world.obj_has_timer(obj, kind));
    Ok(vec![Value::Bool(has)])
}

/// `o:peek_timer("rot-corpse")`: the turn it runs out, 0 for none.
// C: nhlobj.c l_obj_timer_peek
fn l_obj_timer_peek(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    if args.len() != 2 {
        return Err(nhl_error(lua, "l_obj_timer_peek: Wrong args"));
    }
    let when = obj_and_timer(lua, world, &args)?.map_or(0, |(obj, kind)| {
        world.peek_timer(kind, ObjectTimerTarget::Active(obj))
    });
    Ok(vec![Value::Int(when as i64)])
}

/// `o:stop_timer("rot-corpse")` gives the turns that were left; `o:stop_timer()` stops all.
// C: nhlobj.c l_obj_timer_stop
fn l_obj_timer_stop(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    match args.len() {
        1 => {
            if let Some(obj) = l_obj_check(lua, &args, 1)? {
                world.cancel_object_timers(ObjectTimerTarget::Active(obj));
            }
            Ok(Vec::new())
        }
        2 => {
            let left = obj_and_timer(lua, world, &args)?.and_then(|(obj, kind)| {
                world.stop_object_timer(ObjectTimerTarget::Active(obj), kind)
            });
            Ok(vec![Value::Int(left.unwrap_or(0) as i64)])
        }
        _ => Err(nhl_error(lua, "l_obj_timer_stop: Wrong args")),
    }
}

/// `o:start_timer("zombify-mon", 10)`.
// C: nhlobj.c l_obj_timer_start
fn l_obj_timer_start(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    if args.len() != 3 {
        return Err(nhl_error(lua, "l_obj_timer_start: Wrong args"));
    }
    let timer = obj_and_timer(lua, world, &args)?;
    let when = lua.check_int(args.get(2), 3)?;
    if let Some((obj, kind)) = timer.filter(|_| when > 0) {
        let target = ObjectTimerTarget::Active(obj);
        if world.obj_has_timer(obj, kind) {
            world.stop_object_timer(target, kind);
        }
        // the object has no such timer now, so it starts
        let _ = world.start_object_timer_signed(target, kind, when);
    }
    Ok(Vec::new())
}

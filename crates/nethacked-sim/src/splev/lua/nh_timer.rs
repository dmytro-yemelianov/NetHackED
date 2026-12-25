//! C `nhlua.c`: the timers of a square that a file reads and sets (`nh.start_timer_at`).

use nethacked_lua::{Error, Value};
use nethacked_types::Coord;

use super::args::nhl_error;
use super::des::HostFns;
use super::nh_level::nhl_get_xy_params;
use super::State;
use crate::monmove::isok;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::world::SimulationWorld;

type Ret = Result<Vec<Value>, Error>;

pub(super) const NH: HostFns = &[
    ("has_timer_at", nhl_timer_has_at),
    ("peek_timer_at", nhl_timer_peek_at),
    ("stop_timer_at", nhl_timer_stop_at),
    ("start_timer_at", nhl_timer_start_at),
];

/// The timer a file names, in the order of C's `enum timeout_types` (timeout.h).
// C: nhlua.c nhl_get_timertype
pub(super) fn nhl_get_timertype(
    lua: &State,
    args: &[Value],
    index: i32,
) -> Result<Option<ObjectTimerKind>, Error> {
    const TIMERSTR: [&str; 9] = [
        "rot-organic",
        "rot-corpse",
        "revive-mon",
        "zombify-mon",
        "burn-obj",
        "hatch-egg",
        "fig-transform",
        "shrink-glob",
        "melt-ice",
    ];
    // a negative index is from the end, as on C's stack
    let at = match index {
        i if i < 0 => args.len().checked_sub(i.unsigned_abs() as usize),
        i => (i as usize).checked_sub(1),
    };
    let v = at.and_then(|at| args.get(at));
    Ok(match lua.check_option(v, index, None, &TIMERSTR)? {
        0 => Some(ObjectTimerKind::RotOrganic),
        1 => Some(ObjectTimerKind::RotCorpse),
        2 => Some(ObjectTimerKind::ReviveMonster),
        3 => Some(ObjectTimerKind::ZombifyMon),
        4 => Some(ObjectTimerKind::BurnObject),
        5 => Some(ObjectTimerKind::HatchEgg),
        6 => Some(ObjectTimerKind::FigTransform),
        7 => Some(ObjectTimerKind::ShrinkGlob),
        8 => Some(ObjectTimerKind::MeltIceAway),
        _ => None,
    })
}

/// C `timer_is_pos(kind)` (timeout.h): a timer of a square.
fn timer_is_pos(kind: Option<ObjectTimerKind>) -> Option<ObjectTimerKind> {
    kind.filter(|kind| *kind == ObjectTimerKind::MeltIceAway)
}

/// The square the arguments give, or the error `name: Wrong args`. `None` when it is not one of
/// the level.
fn timer_square(
    lua: &State,
    world: &SimulationWorld,
    args: &[Value],
    name: &str,
) -> Result<Option<Coord>, Error> {
    match nhl_get_xy_params(lua, args)? {
        Some((x, y)) => {
            let (x, y) = world.cvt_to_abscoord(x as i32, y as i32);
            Ok(isok(x, y))
        }
        None => Err(nhl_error(lua, &format!("{name}: Wrong args"))),
    }
}

/// `nh.has_timer_at(x, y, "melt-ice")`.
// C: nhlua.c nhl_timer_has_at
fn nhl_timer_has_at(lua: &mut State, world: &mut SimulationWorld, mut args: Vec<Value>) -> Ret {
    let kind = nhl_get_timertype(lua, &args, -1)?;
    args.pop();
    let at = timer_square(lua, world, &args, "nhl_timer_has_at")?;
    let when = kind.zip(at).map_or(0, |(k, at)| {
        world.peek_timer(k, ObjectTimerTarget::Spot(at))
    });
    Ok(vec![Value::Bool(when > 0)])
}

/// The turn the timer runs out; 0 for none.
// C: nhlua.c nhl_timer_peek_at
fn nhl_timer_peek_at(lua: &mut State, world: &mut SimulationWorld, mut args: Vec<Value>) -> Ret {
    let kind = nhl_get_timertype(lua, &args, -1)?;
    args.pop();
    let at = timer_square(lua, world, &args, "nhl_timer_peek_at")?;
    let when = timer_is_pos(kind).zip(at).map_or(0, |(k, at)| {
        world.peek_timer(k, ObjectTimerTarget::Spot(at))
    });
    Ok(vec![Value::Int(when as i64)])
}

// C: nhlua.c nhl_timer_stop_at
fn nhl_timer_stop_at(lua: &mut State, world: &mut SimulationWorld, mut args: Vec<Value>) -> Ret {
    let kind = nhl_get_timertype(lua, &args, -1)?;
    args.pop();
    let at = timer_square(lua, world, &args, "nhl_timer_stop_at")?;
    if let Some((kind, at)) = timer_is_pos(kind).zip(at) {
        world.spot_stop_timers(at, kind);
    }
    Ok(Vec::new())
}

/// `nh.start_timer_at(x, y, "melt-ice", 10)`.
// C: nhlua.c nhl_timer_start_at
fn nhl_timer_start_at(lua: &mut State, world: &mut SimulationWorld, mut args: Vec<Value>) -> Ret {
    let kind = nhl_get_timertype(lua, &args, -2)?;
    let when = lua.to_int(args.last());
    args.truncate(args.len().saturating_sub(2));
    let at = timer_square(lua, world, &args, "nhl_timer_start_at")?;
    if let Some((kind, at)) = timer_is_pos(kind).zip(at) {
        world.spot_stop_timers(at, kind);
        // C's start_timer does not fail here: the square's timer was just stopped
        let _ = world.start_object_timer_signed(ObjectTimerTarget::Spot(at), kind, when);
    }
    Ok(Vec::new())
}

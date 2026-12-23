//! C `nhlsel.c`: the operators of the selections.

use nethacked_lua::Value;

use super::lua::{l_selection_check, l_selection_push_copy, l_selection_push_new};
use super::lua::{push_clone, top, Ret};
use super::{squares_of, Selection};
use crate::splev::lua::des::HostFns;
use crate::splev::lua::State;
use crate::world::{NhRect, SimulationWorld};

/// C `l_selection_meta[]` but for `__gc`.
pub(super) const META: HostFns = &[
    ("__unm", l_selection_not),
    ("__band", l_selection_and),
    ("__bor", l_selection_or),
    ("__bxor", l_selection_xor),
    ("__bnot", l_selection_not),
    ("__add", l_selection_or),
    ("__sub", l_selection_sub),
];

/// `sel:negate()` gives the other squares, `selection.negate()` all.
///
/// `-sel` and `~sel` do not work in C, and no file of the game has them: Lua calls the operator
/// with the operand twice, so `l_selection_clone` fills the second one, the file negates its own
/// selection and gets an empty one.
// C: nhlsel.c l_selection_not
pub(super) fn l_selection_not(
    lua: &mut State,
    _world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Ret {
    if args.is_empty() {
        args.push(l_selection_push_new(lua));
        l_selection_check(lua, &args, 1)?.selection_clear(1);
    } else {
        push_clone(lua, &mut args)?;
        l_selection_check(lua, &args, 2)?.selection_not();
    }
    top(args)
}

/// Each square of the two selections' bounds by `op`, and those bounds. C takes the bounds as
/// they are, dirty or not: the squares outside them are lost.
fn combined(
    lua: &mut State,
    args: &[Value],
    op: fn(i32, i32) -> i32,
) -> Result<(Selection, NhRect), nethacked_lua::Error> {
    let sela = l_selection_check(lua, args, 1)?.selection_clone();
    let selb = l_selection_check(lua, args, 2)?;
    let mut selr = Selection::selection_new();
    let rect = SimulationWorld::rect_bounds(sela.bounds, selb.bounds);
    for (x, y) in squares_of(rect) {
        let val = op(sela.selection_getpoint(x, y), selb.selection_getpoint(x, y));
        selr.selection_setpoint(x, y, val);
    }
    Ok((selr, rect))
}

// C: nhlsel.c l_selection_and
fn l_selection_and(lua: &mut State, _world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let (selr, _) = combined(lua, &args, |a, b| a & b)?;
    Ok(vec![l_selection_push_copy(lua, &selr)?])
}

// C: nhlsel.c l_selection_or
fn l_selection_or(lua: &mut State, _world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let (mut selr, rect) = combined(lua, &args, |a, b| a | b)?;
    selr.bounds = rect;
    Ok(vec![l_selection_push_copy(lua, &selr)?])
}

// C: nhlsel.c l_selection_xor
fn l_selection_xor(lua: &mut State, _world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let (mut selr, _) = combined(lua, &args, |a, b| a ^ b)?;
    selr.selection_recalc_bounds();
    Ok(vec![l_selection_push_copy(lua, &selr)?])
}

/// The squares of the first that are not of the second.
// C: nhlsel.c l_selection_sub
fn l_selection_sub(lua: &mut State, _world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let (mut selr, _) = combined(lua, &args, |a, b| (a ^ b) & a)?;
    selr.selection_recalc_bounds();
    Ok(vec![l_selection_push_copy(lua, &selr)?])
}

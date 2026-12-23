//! C `nhlsel.c`: the functions of `selection` that draw a shape or find one on the level.

use nethacked_lua::{Error, Value};

use super::lua::{
    any_loc, check_coordxy, check_integer, l_selection_check, l_selection_push_new, opt_integer,
    push_clone, top, Ret,
};
use super::{SelGradient, Selection, W_ANY, W_EAST, W_NORTH, W_RANDOM, W_SOUTH, W_WEST};
use crate::monmove::isok;
use crate::splev::lua::args::{
    get_table_int, get_table_int_opt, get_table_option, lcheck_param_table, nhl_error,
};
use crate::splev::lua::des::HostFns;
use crate::splev::lua::State;
use crate::splev::map::MapFragment;
use crate::world::SimulationWorld;

pub(super) const METHODS: HostFns = &[
    ("line", l_selection_line),
    ("randline", l_selection_randline),
    ("rect", l_selection_rect),
    ("fillrect", l_selection_fillrect),
    ("area", l_selection_fillrect),
    ("grow", l_selection_grow),
    ("match", l_selection_match),
    ("floodfill", l_selection_flood),
    ("circle", l_selection_circle),
    ("ellipse", l_selection_ellipse),
    ("gradient", l_selection_gradient),
];

type Point = (i32, i32);

fn is_number(v: Option<&Value>) -> bool {
    matches!(v, Some(Value::Int(_) | Value::Float(_)))
}

/// The integers `n` and `n + 1`.
fn check_point(lua: &State, args: &[Value], n: usize) -> Result<Point, Error> {
    Ok((
        check_coordxy(lua, args, n)?,
        check_coordxy(lua, args, n + 1)?,
    ))
}

/// `(x1, y1, x2, y2)` or `(sel, x1, y1, x2, y2)`: the stack keeps the selection, a new one when
/// none is given. None for other arguments.
// C: nhlsel.c params_sel_2coords
fn params_sel_2coords(
    lua: &mut State,
    args: &mut Vec<Value>,
) -> Result<Option<(Point, Point)>, Error> {
    match args.len() {
        4 => {
            let points = (check_point(lua, args, 1)?, check_point(lua, args, 3)?);
            *args = vec![l_selection_push_new(lua)];
            Ok(Some(points))
        }
        5 => {
            l_selection_check(lua, args, 1)?;
            let points = (check_point(lua, args, 2)?, check_point(lua, args, 4)?);
            args.truncate(1);
            Ok(Some(points))
        }
        _ => Ok(None),
    }
}

/// What `line`, `rect` and `fillrect` share: the two squares, and `draw` on a clone.
fn two_coords(
    lua: &mut State,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
    illegal: &str,
    draw: fn(&mut Selection, Point, Point),
) -> Ret {
    let Some((from, to)) = params_sel_2coords(lua, &mut args)? else {
        return Err(nhl_error(lua, illegal));
    };
    let (from, to) = (any_loc(world, from), any_loc(world, to));
    push_clone(lua, &mut args)?;
    draw(l_selection_check(lua, &args, 2)?, from, to);
    top(args)
}

/// `sel:line(x1, y1, x2, y2)`.
// C: nhlsel.c l_selection_line
fn l_selection_line(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let illegal = "selection.line: illegal arguments";
    two_coords(lua, world, args, illegal, Selection::selection_do_line)
}

/// `sel:rect(x1, y1, x2, y2)`: its four sides.
// C: nhlsel.c l_selection_rect
fn l_selection_rect(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let illegal = "selection.rect: illegal arguments";
    two_coords(lua, world, args, illegal, |sel, (x1, y1), (x2, y2)| {
        sel.selection_do_line((x1, y1), (x2, y1));
        sel.selection_do_line((x1, y1), (x1, y2));
        sel.selection_do_line((x2, y1), (x2, y2));
        sel.selection_do_line((x1, y2), (x2, y2));
    })
}

/// `selection.area(x1, y1, x2, y2)`, `sel:fillrect(x1, y1, x2, y2)`.
// C: nhlsel.c l_selection_fillrect
fn l_selection_fillrect(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let illegal = "selection.fillrect: illegal arguments";
    two_coords(lua, world, args, illegal, |sel, (x1, y1), (x2, y2)| {
        for y in y1..=y2 {
            // for x1 == x2 the line is C's single square
            sel.selection_do_line((x1, y), (x2, y));
        }
    })
}

/// `sel:randline(x1, y1, x2, y2, roughness)`.
// C: nhlsel.c l_selection_randline
fn l_selection_randline(lua: &mut State, world: &mut SimulationWorld, mut args: Vec<Value>) -> Ret {
    let (mut from, mut to, mut roughness) = ((0, 0), (0, 0), 7);
    if args.len() == 6 {
        l_selection_check(lua, &args, 1)?;
        (from, to) = (check_point(lua, &args, 2)?, check_point(lua, &args, 4)?);
        roughness = check_integer(lua, &args, 6)?;
        args.truncate(1);
    } else if args.len() == 5 && is_number(args.first()) {
        (from, to) = (check_point(lua, &args, 1)?, check_point(lua, &args, 3)?);
        roughness = check_integer(lua, &args, 5)?;
        args = vec![l_selection_push_new(lua)];
    }
    let (from, to) = (any_loc(world, from), any_loc(world, to));
    push_clone(lua, &mut args)?;
    let sel = l_selection_check(lua, &args, 2)?;
    sel.selection_do_randline(world, from, to, roughness as i8, 12);
    top(args)
}

/// `sel:grow()`, `sel:grow("north")`.
// C: nhlsel.c l_selection_grow
fn l_selection_grow(lua: &mut State, world: &mut SimulationWorld, mut args: Vec<Value>) -> Ret {
    let growdirs = ["all", "random", "north", "west", "east", "south"];
    let growdirs2i = [W_ANY, W_RANDOM, W_NORTH, W_WEST, W_EAST, W_SOUTH];
    l_selection_check(lua, &args, 1)?;
    let mut dir = growdirs2i[lua.check_option(args.get(1), 2, Some("all"), &growdirs)?];
    if args.len() == 2 {
        args.pop();
    }
    push_clone(lua, &mut args)?;
    let sel = l_selection_check(lua, &args, 2)?;
    if dir == W_RANDOM {
        dir = world.random_wdir(); // selection_do_grow's own draw
    }
    sel.selection_do_grow(dir);
    top(args)
}

/// `selection.match([[...]])`: the squares around which the level is as the piece of map.
// C: nhlsel.c l_selection_match
fn l_selection_match(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    if args.len() != 1 {
        return Err(nhl_error(lua, "wrong parameters"));
    }
    let mapstr = lua.check_str(args.first(), 1)?;
    let mut mf = MapFragment::mapfrag_fromstr(&String::from_utf8_lossy(&mapstr));
    // C's mapfrag_error, whose other two texts come with the rest of the fragments (L2)
    let Some(fragment) = &mf else {
        // the stub has no world to tell it entered
        world.entered_stub("mapfrag_fromstr");
        return Err(nhl_error(lua, "mapfragment error"));
    };
    let mut sel = Selection::selection_new();
    let (wid, hei) = (sel.wid, sel.hei);
    for (x, y) in (0..hei).flat_map(|y| (1..wid).map(move |x| (x, y))) {
        let matches = fragment.mapfrag_match(world, x, y);
        sel.selection_setpoint(x, y, matches.into());
    }
    sel.selection_recalc_bounds();
    MapFragment::mapfrag_free(&mut mf);
    Ok(vec![super::lua::l_selection_push_copy(lua, &sel)?])
}

/// `selection.floodfill(x, y)`, `selection.floodfill(x, y, true)` with the diagonals: the
/// squares of one type that hang together.
// C: nhlsel.c l_selection_flood
fn l_selection_flood(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    if args.len() != 2 && args.len() != 3 {
        return Err(nhl_error(lua, "wrong parameters"));
    }
    let at = check_point(lua, &args, 1)?;
    let diagonals = args.get(2).is_some_and(Value::truthy);
    let stack = vec![l_selection_push_new(lua)];
    let (x, y) = any_loc(world, at);
    if let Some(c) = isok(x, y) {
        let typ = world.level.get_tile(c).typ();
        world.set_floodfillchk_match_under(typ.into());
        l_selection_check(lua, &stack, 1)?.selection_floodfill(world, x, y, diagonals);
    }
    Ok(stack)
}

/// What `circle` and `ellipse` share: a given selection itself changes.
fn ellipse(
    lua: &mut State,
    world: &mut SimulationWorld,
    sel: Value,
    at: Point,
    radii: Point,
    filled: i32,
) -> Ret {
    let at = any_loc(world, at);
    let stack = vec![sel];
    l_selection_check(lua, &stack, 1)?.selection_do_ellipse(at, radii, filled == 0);
    Ok(stack)
}

/// `selection.circle(x, y, radius)`, `sel:circle(x, y, radius, filled)`.
// C: nhlsel.c l_selection_circle
fn l_selection_circle(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let argc = args.len();
    let (sel, at, r, filled);
    if argc == 3 || (argc == 4 && is_number(args.first())) {
        at = check_point(lua, &args, 1)?;
        r = check_integer(lua, &args, 3)?;
        filled = if argc == 4 {
            check_integer(lua, &args, 4)?
        } else {
            0
        };
        sel = l_selection_push_new(lua);
    } else if argc == 4 || argc == 5 {
        l_selection_check(lua, &args, 1)?;
        at = check_point(lua, &args, 2)?;
        r = check_integer(lua, &args, 4)?;
        filled = opt_integer(lua, &args, 5, 0)?;
        sel = args[0].clone();
    } else {
        return Err(nhl_error(lua, "wrong parameters"));
    }
    ellipse(lua, world, sel, at, (r, r), filled)
}

/// `selection.ellipse(x, y, radius1, radius2)`, `sel:ellipse(x, y, radius1, radius2, filled)`.
// C: nhlsel.c l_selection_ellipse
fn l_selection_ellipse(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let argc = args.len();
    // the place of x
    let n = if argc == 4 || (argc == 5 && is_number(args.first())) {
        1
    } else if argc == 5 || argc == 6 {
        l_selection_check(lua, &args, 1)?;
        2
    } else {
        return Err(nhl_error(lua, "wrong parameters"));
    };
    let at = check_point(lua, &args, n)?;
    let radii = (
        check_integer(lua, &args, n + 2)?,
        check_integer(lua, &args, n + 3)?,
    );
    let filled = opt_integer(lua, &args, n + 4, 0)?;
    let sel = if n == 1 {
        l_selection_push_new(lua)
    } else {
        args[0].clone()
    };
    ellipse(lua, world, sel, at, radii, filled)
}

/// `selection.gradient({ type = "radial", x = 3, y = 5, x2 = 10, y2 = 12, mindist = 4,
/// maxdist = 10 })`.
// C: nhlsel.c l_selection_gradient
fn l_selection_gradient(lua: &mut State, world: &mut SimulationWorld, mut args: Vec<Value>) -> Ret {
    if !matches!(args.as_slice(), [Value::Table(_)]) {
        return Err(nhl_error(lua, "selection.gradient requires table argument"));
    }
    lcheck_param_table(lua, &mut args)?;
    let coordxy = |v: i32| i32::from(v as i16);
    let types = [SelGradient::Radial, SelGradient::Square];
    let names = ["radial", "square"];
    let gtyp = types[get_table_option(lua, &args, "type", Some("radial"), &names)?];
    let x = coordxy(get_table_int(lua, &args, "x")?);
    let y = coordxy(get_table_int(lua, &args, "y")?);
    let x2 = coordxy(get_table_int_opt(lua, &args, "x2", -1)?);
    let y2 = coordxy(get_table_int_opt(lua, &args, "y2", -1)?);
    let from = world.cvt_to_abscoord(x, y);
    // a point left out is moved too, so the test for it below holds only when the map or the
    // room begins at 0, 0: elsewhere the line goes to the square before its corner
    let mut to = world.cvt_to_abscoord(x2, y2);
    let maxdist = coordxy(get_table_int(lua, &args, "maxdist")?);
    let mindist = coordxy(get_table_int_opt(lua, &args, "mindist", 0)?);
    if to == (-1, -1) {
        to = from;
    }
    let stack = vec![l_selection_push_new(lua)];
    let long = |(x, y): Point| (i64::from(x), i64::from(y));
    let sel = l_selection_check(lua, &stack, 1)?;
    sel.selection_do_gradient(world, long(from), long(to), gtyp, long((mindist, maxdist)));
    Ok(stack)
}

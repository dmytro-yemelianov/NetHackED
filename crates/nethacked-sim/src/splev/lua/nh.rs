//! C `nhlua.c`: the table `nh`, its functions of words, chance and names, and `nhc`.
//!
// not modelled: nh.parse_config, nh.eckey, nh.callback, nh.text, nh.menu, nh.getlin,
// nh.gamestate, nh.variable, nh.get_config, nh.get_config_errors, nh.dump_fmtstr, nh.pushkey,
// nh.doturn, nh.debug_flags and nh.test, which no level file calls (M8)

use nethacked_data::monsters::{pmname, MonGender};
use nethacked_data::symbols::OBJECT_CLASS_SYMS;
use nethacked_data::{ItemClass, MonsterSpeciesId, ObjIdx};
use nethacked_i18n::grammar as words;
use nethacked_lua::{Error, Value};
use nethacked_types::{COLNO, ROWNO};

use super::args::nhl_error;
use super::coord::nhl_abs_coord;
use super::des::{register_global, HostFns};
use super::{nh_level, nh_timer, State};
use crate::wish::names::name_to_mon;
use crate::world::{say, SimulationWorld};

type Ret = Result<Vec<Value>, Error>;

const NH: HostFns = &[
    ("abscoord", nhl_abs_coord),
    ("impossible", nhl_impossible),
    ("pline", nhl_pline),
    ("verbalize", nhl_verbalize),
    ("makeplural", nhl_makeplural),
    ("makesingular", nhl_makesingular),
    ("s_suffix", nhl_s_suffix),
    ("ing_suffix", nhl_ing_suffix),
    ("an", nhl_an),
    ("rn2", nhl_rn2),
    ("random", nhl_random),
    ("level_difficulty", nhl_level_difficulty),
    ("is_genocided", nhl_is_genocided),
    ("debug_themerm", nhl_get_debug_themerm_name),
    ("dnum_name", nhl_dnum_name),
    ("int_to_pmname", nhl_int_to_pm_name),
    ("int_to_objname", nhl_int_to_obj_name),
];

/// The tables `nh` and `nhc`.
// C: nhlua.c nhl_init, init_nhc_data
pub(super) fn register(lua: &mut State) {
    register_global(lua, "nh", &[NH, nh_level::NH, nh_timer::NH]);
    let nummons = MonsterSpeciesId::all().count() as i64;
    let first_object = i64::from(ObjIdx::C_FIRST);
    let nhc = lua.new_table();
    for (name, value) in [
        ("COLNO", COLNO as i64),
        ("ROWNO", ROWNO as i64),
        ("NUMMONS", nummons),
        ("LOW_PM", 0),
        ("HIGH_PM", nummons - 1),
        ("FIRST_OBJECT", first_object),
        ("LAST_OBJECT", first_object + ObjIdx::COUNT as i64 - 1),
        // the files are in the program, as in C's data library
        ("DLB", 1),
    ] {
        lua.set(&nhc, Value::str(name), Value::Int(value));
    }
    lua.set_global("nhc", nhc);
}

/// The one string argument of a function that wants just one.
fn only_str(lua: &State, args: &[Value]) -> Result<String, Error> {
    match args {
        [s] => Ok(String::from_utf8_lossy(&lua.check_str(Some(s), 1)?).into_owned()),
        _ => Err(nhl_error(lua, "Wrong args")),
    }
}

/// The one integer argument of a function that wants just one.
fn only_int(lua: &State, args: &[Value]) -> Result<i64, Error> {
    match args {
        [i] => lua.check_int(Some(i), 1),
        _ => Err(nhl_error(lua, "Expected an integer parameter")),
    }
}

// not modelled: the lines "Program in disorder!" and "Please report these messages" (interface)
// C: nhlua.c nhl_impossible
fn nhl_impossible(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let text = only_str(lua, &args)?;
    say(&mut world.making_mut().events, &text);
    Ok(Vec::new())
}

// not modelled: the --More-- a true second argument asks for (interface)
// C: nhlua.c nhl_pline
fn nhl_pline(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    if !(1..=2).contains(&args.len()) {
        return Err(nhl_error(lua, "Wrong args"));
    }
    let text = only_str(lua, &args[..1])?;
    say(&mut world.making_mut().events, &text);
    Ok(Vec::new())
}

// C: nhlua.c nhl_verbalize
fn nhl_verbalize(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let text = only_str(lua, &args)?;
    say(&mut world.making_mut().events, &format!("\"{text}\""));
    Ok(Vec::new())
}

// C: nhlua.c nhl_makeplural
fn nhl_makeplural(lua: &mut State, _: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    Ok(vec![Value::str(words::makeplural(&only_str(lua, &args)?))])
}

// C: nhlua.c nhl_makesingular
fn nhl_makesingular(lua: &mut State, _: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let singular = words::makesingular(&only_str(lua, &args)?);
    Ok(vec![Value::str(singular)])
}

// C: nhlua.c nhl_s_suffix
fn nhl_s_suffix(lua: &mut State, _: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    Ok(vec![Value::str(words::s_suffix(&only_str(lua, &args)?))])
}

// C: nhlua.c nhl_ing_suffix
fn nhl_ing_suffix(lua: &mut State, _: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    Ok(vec![Value::str(nethacked_i18n::ing_suffix(&only_str(
        lua, &args,
    )?))])
}

// C: nhlua.c nhl_an
fn nhl_an(lua: &mut State, _: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    Ok(vec![Value::str(words::an(&only_str(lua, &args)?))])
}

/// C's `rn2` of the cast `(int) x`; its answer to what is not above 0 is 0, without a draw.
fn rn2_of(world: &mut SimulationWorld, x: i64) -> i64 {
    match u32::try_from(x as i32) {
        Ok(x @ 1..) => world.rn2(x).into(),
        _ => 0,
    }
}

/// `nh.rn2(10)`.
// C: nhlua.c nhl_rn2
fn nhl_rn2(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    match args.as_slice() {
        [x] => Ok(vec![Value::Int(rn2_of(world, lua.check_int(Some(x), 1)?))]),
        _ => Err(nhl_error(lua, "Wrong args")),
    }
}

/// `nh.random(10)` is `rn2(10)`, `nh.random(5, 8)` is `5 + rn2(8)`.
// C: nhlua.c nhl_random
fn nhl_random(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let (from, range) = match args.as_slice() {
        [x] => (0, lua.check_int(Some(x), 1)?),
        [from, x] => (lua.check_int(Some(from), 1)?, lua.check_int(Some(x), 2)?),
        _ => return Err(nhl_error(lua, "Wrong args")),
    };
    let value = from.wrapping_add(rn2_of(world, range));
    Ok(vec![Value::Int(value)])
}

// C: nhlua.c nhl_level_difficulty
fn nhl_level_difficulty(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    if !args.is_empty() {
        let msg = "level_difficulty should not have any args";
        return Err(nhl_error(lua, msg));
    }
    Ok(vec![Value::Int(world.hero_level_difficulty().into())])
}

/// `nh.is_genocided("vampire")`.
// C: nhlua.c nhl_is_genocided
fn nhl_is_genocided(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let name = only_str(lua, &args)?;
    let species = name_to_mon(name.as_bytes(), &mut None);
    let genocided = species.is_some_and(|id| {
        let def = world.ruleset.monster_by_id(id);
        def.is_some_and(|def| world.actor_is_genocided(&def.name))
    });
    Ok(vec![Value::Bool(genocided)])
}

/// `nh.debug_themerm(isfill)`: the themed room, or its filling, that a test asked for
/// (C's environment variables, read in wizard mode); nil in play.
// C: nhlua.c nhl_get_debug_themerm_name
fn nhl_get_debug_themerm_name(
    lua: &mut State,
    world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Ret {
    let [is_fill] = args.as_slice() else {
        let msg = "debug_themerm should have 1 boolean arg";
        return Err(nhl_error(lua, msg));
    };
    let making = world.making_mut();
    let name = match is_fill.truthy() {
        true => &making.themermfill,
        false => &making.themerm,
    };
    let name = name.as_deref().filter(|name| !name.is_empty());
    Ok(vec![name.map_or(Value::Nil, Value::str)])
}

/// `nh.dnum_name(u.dnum)`.
// C: nhlua.c nhl_dnum_name
fn nhl_dnum_name(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let dnum = usize::try_from(only_int(lua, &args)?).ok();
    let dungeon = dnum.and_then(|dnum| world.dungeon.dungeons.get(dnum));
    let name = dungeon.map_or("", |dungeon| dungeon.dname.as_str());
    Ok(vec![Value::str(name)])
}

/// The neutral name of a monster type; empty for a number that is none.
// C: nhlua.c nhl_int_to_pm_name
fn nhl_int_to_pm_name(lua: &mut State, _: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let i = usize::try_from(only_int(lua, &args)?).ok();
    let id = i.and_then(|i| MonsterSpeciesId::all().nth(i));
    let name = id.map_or("", |id| pmname(id, MonGender::Neutral));
    Ok(vec![Value::str(name)])
}

/// The name and the class symbol of an object type; two empty strings for a number that is
/// none, or a type without a name.
// C: nhlua.c nhl_int_to_obj_name
fn nhl_int_to_obj_name(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    // not modelled: the names of the strange and the generic objects, 0 to 17 (M8)
    let otyp = u16::try_from(only_int(lua, &args)?).ok();
    let kind = otyp.and_then(ObjIdx::from_c_otyp).and_then(ObjIdx::kind);
    let def = kind.and_then(|kind| world.ruleset.item_by_id(kind));
    let (name, class) = def.map_or((String::new(), String::new()), |def| {
        (def.name.clone(), def_oc_sym(def.class).into())
    });
    Ok(vec![Value::str(name), Value::str(class)])
}

/// C `def_oc_syms[class].sym`.
pub(super) fn def_oc_sym(class: ItemClass) -> char {
    let row = OBJECT_CLASS_SYMS.iter().find(|row| row.class == class);
    row.map_or(' ', |row| row.symbol)
}

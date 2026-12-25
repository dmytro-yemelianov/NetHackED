//! `des.feature`, `des.grave` and `des.engraving`.

use nethacked_lua::{Error, Lua, Value};
use nethacked_types::{Coord, Tile};

use super::packed;
use crate::mklev::DUST;
use crate::monmove::isok;
use crate::splev::lua::args::*;
use crate::splev::lua::coord::{get_coord, get_table_xy_or_coord};
use crate::splev::lua::location::{ANY_LOC, DRY};
use crate::vault::typ::{POOL, TREE};
use crate::world::SimulationWorld;

// rm.h:51-90
const FOUNTAIN: i16 = 28;
const THRONE: i16 = 29;
const SINK: i16 = 30;

/// C `l_table_getset_feature_flag(L, x, y, name, flag)`: the flag of a feature that the field
/// `name` sets or clears, or leaves to chance; absent, it stays.
// C: sp_lev.c l_table_getset_feature_flag
fn l_table_getset_feature_flag(
    lua: &Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    args: &[Value],
    name: &str,
    flag: &mut bool,
) -> Result<(), Error> {
    match get_table_boolean_opt(lua, args, name, -2)? {
        -2 => {}
        -1 => *flag = world.rn2(2) != 0,
        val => *flag = val != 0,
    }
    Ok(())
}

/// `lspo_feature`: what the table says of the feature at `at`.
// C: sp_lev.c lspo_feature
fn feature_flags(
    lua: &Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    args: &[Value],
    at: Coord,
) -> Result<(), Error> {
    let mut tile = world.level.get_tile(at).clone();
    let mut set =
        |name: &str, flag: &mut bool| l_table_getset_feature_flag(lua, world, args, name, flag);
    match &mut tile {
        Tile::Fountain { looted, warned, .. } => {
            set("looted", looted)?;
            set("warned", warned)?;
        }
        Tile::Sink {
            pudding,
            dishwasher,
            ring,
        } => {
            set("pudding", pudding)?;
            set("dishwasher", dishwasher)?;
            set("ring", ring)?;
        }
        Tile::Throne { looted } => set("looted", looted)?,
        Tile::Tree { looted, swarm } => {
            set("looted", looted)?;
            set("swarm", swarm)?;
        }
        _ => return Ok(()),
    }
    world.level.set_tile(at, tile);
    Ok(())
}

/// C `lspo_feature(L)`: `des.feature("fountain", x, y)`, `des.feature("fountain", { x, y })`,
/// `des.feature("fountain")` or `des.feature({ type =, x =, y =, looted = })`.
// C: sp_lev.c lspo_feature
pub fn lspo_feature(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    const FEATURES: [&str; 5] = ["fountain", "sink", "pool", "throne", "tree"];
    const FEATURES2I: [i16; 5] = [FOUNTAIN, SINK, POOL as i16, THRONE, TREE as i16];
    world.create_des_coder();
    let mut can_have_flags = false;
    let named =
        |lua: &Lua<SimulationWorld>, v: &Value| lua.check_option(Some(v), 1, None, &FEATURES);
    let (kind, (x, y)) = match &args[..] {
        [name @ Value::Str(_)] => (named(lua, name)?, (-1, -1)),
        [name @ Value::Str(_), at @ Value::Table(_)] => {
            let kind = named(lua, name)?;
            (kind, get_coord(lua, at)?.unwrap_or((-1, -1)))
        }
        [name, x, y] => {
            let kind = named(lua, name)?;
            let x = lua.check_int(Some(x), 2)?;
            (kind, (x, lua.check_int(Some(y), 3)?))
        }
        _ => {
            lcheck_param_table(lua, &mut args)?;
            can_have_flags = true;
            let at = get_table_xy_or_coord(lua, &args)?;
            (get_table_option(lua, &args, "type", None, &FEATURES)?, at)
        }
    };
    let typ = FEATURES2I[kind];
    // a regular space, no rock or other furniture; or assume the author knows what they're doing
    let humidity = if (x, y) == (-1, -1) { DRY } else { ANY_LOC };
    let croom = world.coder_croom();
    let (x, y) = world.get_location_coord(humidity, croom, packed(x, y));
    world.sel_set_feature(x, y, typ);
    let made = isok(x, y).filter(|&at| i16::from(world.level.get_tile(at).typ()) == typ);
    if let Some(at) = made.filter(|_| can_have_flags) {
        feature_flags(lua, world, &args, at)?;
    }
    Ok(Vec::new())
}

/// C `lspo_grave(L)`: `des.grave({ x =, y =, text = })` or `des.grave(x, y, "text")`.
// C: sp_lev.c lspo_grave
pub fn lspo_grave(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    let ((x, y), txt) = if let [x, y, txt] = &args[..] {
        let at = (lua.check_int(Some(x), 1)?, lua.check_int(Some(y), 2)?);
        let txt = lua.check_str(Some(txt), 3)?;
        (at, Some(String::from_utf8_lossy(&txt).into_owned()))
    } else {
        lcheck_param_table(lua, &mut args)?;
        let at = get_table_xy_or_coord(lua, &args)?;
        (at, get_table_str_opt(lua, world, &args, "text", None)?)
    };
    let croom = world.coder_croom();
    let (x, y) = world.get_location_coord(DRY, croom, packed(x, y));
    if let Some(at) = isok(x, y).filter(|&at| world.trap_at(at).is_none()) {
        let (disturbed, empty) = (false, false);
        world.level.set_tile(at, Tile::Grave { disturbed, empty });
        world.make_grave(at, txt.as_deref());
    }
    Ok(Vec::new())
}

/// C `lspo_engraving(L)`: `des.engraving({ x =, y =, type =, text =, degrade =,
/// guardobjects = })` or `des.engraving({ x, y }, "engrave", "text")`.
// C: sp_lev.c lspo_engraving
pub fn lspo_engraving(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    // C's engrtypes2i[] is DUST, ENGRAVE, BURN, MARK, ENGR_BLOOD: 1 to 5 (engrave.h)
    const ENGRTYPES: [&str; 5] = ["dust", "engrave", "burn", "mark", "blood"];
    world.create_des_coder();
    let (mut wipeout, mut guardobjs) = (true, false);
    let ((x, y), etyp, txt) = match &args[..] {
        [_] => {
            lcheck_param_table(lua, &mut args)?;
            let at = get_table_xy_or_coord(lua, &args)?;
            let etyp = get_table_option(lua, &args, "type", Some("engrave"), &ENGRTYPES)?;
            let txt = get_table_str(lua, &args, "text")?;
            wipeout = get_table_boolean_opt(lua, &args, "degrade", 1)? != 0;
            guardobjs = get_table_boolean_opt(lua, &args, "guardobjects", 0)? != 0;
            (at, etyp, txt)
        }
        [at, etyp, txt] => {
            let at = get_coord(lua, at)?.unwrap_or((-1, -1));
            let etyp = lua.check_option(Some(etyp), 2, Some("engrave"), &ENGRTYPES)?;
            let txt = lua.check_str(Some(txt), 3)?;
            (at, etyp, String::from_utf8_lossy(&txt).into_owned())
        }
        _ => return Err(nhl_error(lua, "Wrong parameters")),
    };
    let croom = world.coder_croom();
    let (x, y) = world.get_location_coord(DRY, croom, packed(x, y));
    let Some(at) = isok(x, y) else {
        return Ok(Vec::new()); // C would engrave outside of the level
    };
    world.make_engr_at(at, &txt, "", 0, DUST + etyp as i32);
    if let Some(mut ep) = world.engr_at(at).cloned() {
        ep.guardobjects = guardobjs;
        ep.nowipeout = !wipeout;
        world.level.set_engraving(at, ep);
    }
    Ok(Vec::new())
}

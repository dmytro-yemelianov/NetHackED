//! C `sp_lev.c`: what is done to a whole level. L1's.

mod doors;
mod finish;
mod flip;
mod flip_beings;
mod flip_map;
mod maze;
mod premap;
mod way_out;

use nethacked_lua::{Error, Lua, Value};

use crate::splev::lua::args::{get_table_int, get_table_int_opt, lcheck_param_table, nhl_error};
use crate::splev::lua::HostFns;
use crate::world::SimulationWorld;

/// This card's functions of the table `des`, by the name a level file calls them with.
// C: sp_lev.c nhl_functions
pub const DES: HostFns = &[
    ("message", lspo_message),
    ("mineralize", lspo_mineralize),
    ("wallify", lspo_wallify),
    ("reset_level", lspo_reset_level),
    ("finalize_level", lspo_finalize_level),
];

/// C `region` (sp_lev.h).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpRegion {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
    pub rtype: i16,
    pub rlit: i16,
    pub rirreg: i16,
}

type Ret = Result<Vec<Value>, Error>;

/// C `lspo_message(L)`: `des.message("What a strange feeling!")`, told when the hero arrives; a
/// second one is another line.
// C: sp_lev.c lspo_message
pub fn lspo_message(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Ret {
    if args.is_empty() {
        return Err(nhl_error(lua, "Wrong parameters"));
    }
    world.create_des_coder();
    let msg = lua.check_str(args.first(), 1)?;
    let msg = String::from_utf8_lossy(&msg);
    match &mut world.lev_message {
        Some(levmsg) => {
            levmsg.push('\n');
            levmsg.push_str(&msg);
        }
        none => *none = Some(msg.into_owned()),
    }
    Ok(Vec::new())
}

/// C `lspo_mineralize(L)`: `des.mineralize({ gem_prob = 10, gold_prob = 20, kelp_moat = 25,
/// kelp_pool = 100 })`; a field left out is as `mineralize` has it.
// C: sp_lev.c lspo_mineralize
pub fn lspo_mineralize(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Ret {
    world.create_des_coder();
    lcheck_param_table(lua, &mut args)?;
    let gem_prob = get_table_int_opt(lua, &args, "gem_prob", -1)?;
    let gold_prob = get_table_int_opt(lua, &args, "gold_prob", -1)?;
    let kelp_moat = get_table_int_opt(lua, &args, "kelp_moat", -1)?;
    let kelp_pool = get_table_int_opt(lua, &args, "kelp_pool", -1)?;
    world.mineralize(kelp_pool, kelp_moat, gold_prob, gem_prob, true);
    Ok(Vec::new())
}

/// C `lspo_wallify(L)`: `des.wallify({ x1 = 1, y1 = 1, x2 = 9, y2 = 9 })`, or `des.wallify()`
/// for the whole map.
// C: sp_lev.c lspo_wallify
pub fn lspo_wallify(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Ret {
    world.create_des_coder();
    let (mut dx1, mut dy1, mut dx2, mut dy2) = (-1, -1, -1, -1);
    if args.len() == 1 {
        dx1 = get_table_int(lua, &args, "x1")?;
        dy1 = get_table_int(lua, &args, "y1")?;
        dx2 = get_table_int(lua, &args, "x2")?;
        dy2 = get_table_int(lua, &args, "y2")?;
    }
    let map = world.making_mut();
    let or = |given: i32, map: i32| if given < 0 { map } else { given };
    let (x1, y1) = (or(dx1, map.xstart - 1), or(dy1, map.ystart - 1));
    let x2 = or(dx2, map.xstart + map.xsize + 1);
    let y2 = or(dy2, map.ystart + map.ysize + 1);
    world.wallify_map(x1, y1, x2, y2);
    Ok(Vec::new())
}

/// C `lspo_reset_level(L)`: `des.reset_level()`, a level of rock to build a test's level on.
// C: sp_lev.c lspo_reset_level
pub fn lspo_reset_level(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Ret {
    let hero = world.hero_coord();
    let _wtower = world.In_W_tower(hero.x as i32, hero.y as i32, world.u_uz());
    // not modelled: iflags.lua_testing, which only silences an impossible of lspo_object (M8)
    world.making_mut().coder = None;
    world.create_des_coder();
    // not modelled: makemap_prepost(TRUE, wtower), wizard mode's new level: who and what was on
    // the old one stays (M8)
    world.in_mklev = true;
    world.oinit(); // assign level dependent obj probabilities
    world.clear_level_structures();
    Ok(Vec::new())
}

/// C `lspo_finalize_level(L)`: `des.finalize_level()`, the end of a test's level.
// C: sp_lev.c lspo_finalize_level
pub fn lspo_finalize_level(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Ret {
    let hero = world.hero_coord();
    let _wtower = world.In_W_tower(hero.x as i32, hero.y as i32, world.u_uz());
    world.create_des_coder();
    world.with_events(|world, events| {
        world.finish_special(events);
        world.level_finalize_topology();
        for i in 0..world.level.nroom {
            world.fill_special_room(i, events);
        }
    });
    // not modelled: makemap_prepost(FALSE, wtower), wizard mode's new level: the hero is put on
    // it, and its message is told (M8)
    Ok(Vec::new())
}

//! C `nhlua.c`: the table `u`, what a file reads of the hero.

use nethacked_lua::{Error, Value};

use super::args::nhl_error;
use super::des::{register_global, HostFns};
use super::obj::{nhl_obj_u_giveobj, nhl_push_obj};
use super::State;
use crate::world::SimulationWorld;

type Ret = Result<Vec<Value>, Error>;

const NHL_U_FUNCTIONS: HostFns = &[
    ("clear_inventory", nhl_u_clear_inventory),
    ("giveobj", nhl_obj_u_giveobj),
];

// C: nhlua.c init_u_data
pub(super) fn init_u_data(lua: &mut State) {
    register_global(lua, "u", &[NHL_U_FUNCTIONS]);
    let meta = lua.new_table();
    lua.register(&meta, "__index", nhl_meta_u_index);
    lua.register(&meta, "__newindex", nhl_meta_u_newindex);
    let u = lua.global("u");
    lua.set_metatable(&u, &meta);
}

/// `u.depth`, `u.role` and the rest: the fields are read when they are asked for.
// C: nhlua.c nhl_meta_u_index
fn nhl_meta_u_index(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let key = lua.check_str(args.get(1), 2)?;
    let value = match key.as_slice() {
        b"inventory" => {
            let first = world.invent().first().copied();
            nhl_push_obj(lua, world, first)
        }
        b"role" => Value::str(world.role_name()),
        b"uhave_amulet" => Value::Int(world.hero_has_amulet().into()),
        b"invocation_level" => Value::Bool(world.invocation_lev()),
        key => match hero_number(world, key) {
            Some(number) => Value::Int(number),
            None => return Err(nhl_error(lua, "Unknown u table index")),
        },
    };
    Ok(vec![value])
}

/// The fields that are numbers.
// not modelled: dx, dy, dz (interface, M8); no level file reads them
// C: nhlua.c nhl_meta_u_index
fn hero_number(world: &SimulationWorld, key: &[u8]) -> Option<i64> {
    let at = world.hero_coord();
    let uz = world.u_uz();
    Some(match key {
        b"ux" => at.x as i64,
        b"uy" => at.y as i64,
        b"tx" => world.hero_rooms.tx.into(),
        b"ty" => world.hero_rooms.ty.into(),
        b"ulevel" => world.hero_level().into(),
        b"ulevelmax" => world.progress.level_max.into(),
        b"uhunger" => world.player_nutrition.into(),
        b"nv_range" => world.plight.nv_range.into(),
        b"xray_range" => world.plight.xray_range.into(),
        b"umonster" => world.hero.umonster as i64,
        b"umonnum" => world.hero.umonnum as i64,
        b"mh" => world.hero.mh.into(),
        b"mhmax" => world.hero.mhmax.into(),
        b"mtimedone" => world.hero.mtimedone.into(),
        b"dlevel" => uz.dlevel.into(),
        b"dnum" => uz.dnum.into(),
        b"uluck" => world.player_luck.into(),
        b"uhp" => world.uhp().0.into(),
        b"uhpmax" => world.uhp().1.into(),
        b"uen" => world.player_pw.into(),
        b"uenmax" => world.player_max_pw.into(),
        b"moves" => world.scheduler.turn as i64,
        b"depth" => world.depth(uz).into(),
        _ => return None,
    })
}

// C: nhlua.c nhl_meta_u_newindex
fn nhl_meta_u_newindex(lua: &mut State, _: &mut SimulationWorld, _: Vec<Value>) -> Ret {
    Err(nhl_error(lua, "Cannot set u table values"))
}

// C: nhlua.c nhl_u_clear_inventory
fn nhl_u_clear_inventory(_: &mut State, world: &mut SimulationWorld, _: Vec<Value>) -> Ret {
    while let Some(&first) = world.invent().first() {
        world.useupall(first);
    }
    Ok(Vec::new())
}

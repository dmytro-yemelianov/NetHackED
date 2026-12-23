//! `des.stair` and `des.ladder`.

use nethacked_arena::DLevel;
use nethacked_lua::{Error, Lua, Value};
use nethacked_types::Tile;

use super::packed;
use crate::monmove::isok;
use crate::splev::lua::args::*;
use crate::splev::lua::coord::{get_table_xy_or_coord, SP_COORD_IS_RANDOM};
use crate::splev::lua::location::DRY;
use crate::splev::lua::nhl_get_xy_params;
use crate::world::SimulationWorld;

/// C `good_stair_loc(x, y)`: floor, a corridor or ice.
// C: sp_lev.c good_stair_loc
fn good_stair_loc(world: &SimulationWorld, x: i32, y: i32) -> bool {
    isok(x, y).is_some_and(|at| {
        matches!(
            world.level.get_tile(at),
            Tile::Room | Tile::Corr | Tile::Ice { .. }
        )
    })
}

/// C `l_create_stairway(L, using_ladder)`: stairs or a ladder, up or down, at a square or one
/// by chance.
// C: sp_lev.c l_create_stairway
fn l_create_stairway(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
    using_ladder: bool,
) -> Result<Vec<Value>, Error> {
    const STAIRDIRS: [&str; 2] = ["down", "up"];
    world.create_des_coder();
    let mut up = false; // default is down
    let (x, y) = if matches!(args[..], [Value::Table(_)]) {
        let at = get_table_xy_or_coord(lua, &args)?;
        up = get_table_option(lua, &args, "dir", Some("down"), &STAIRDIRS)? == 1;
        at
    } else {
        if let Some(Value::Str(_)) = args.first() {
            up = lua.check_option(args.first(), 1, Some("down"), &STAIRDIRS)? == 1;
            args.remove(0);
        }
        nhl_get_xy_params(lua, &args)?.unwrap_or((-1, -1))
    };
    let scoord = packed(x, y);
    let random = scoord & SP_COORD_IS_RANDOM != 0;
    let croom = world.coder_croom();
    let ok =
        ((x, y) == (-1, -1)).then_some(good_stair_loc as fn(&SimulationWorld, i32, i32) -> bool);
    let (x, y) = world.get_location_coord_with(DRY, croom, scoord, ok);
    let Some(at) = isok(x, y) else {
        return Ok(Vec::new()); // C would write outside of the level
    };
    if world.trap_at(at).is_some() {
        world.with_events(|world, events| world.deltrap(at, events));
    }
    world.making_mut().splev_map[at.x][at.y] = true;
    if using_ladder {
        let uz = world.u_uz();
        let dest = DLevel {
            dnum: uz.dnum,
            dlevel: uz.dlevel + if up { -1 } else { 1 },
        };
        world.stairway_add(at, up, true, dest);
        world.level.set_tile(at, Tile::Ladder { up });
        if up {
            world.level.stairs_up = at;
        } else {
            world.level.stairs_down = at;
        }
    } else {
        world.mkstairs(at, up, croom.unwrap_or_default(), !random);
    }
    Ok(Vec::new())
}

/// C `lspo_stair(L)`: `des.stair("up")`, `des.stair({ dir =, x =, y = })`,
/// `des.stair("down", x, y)`.
// C: sp_lev.c lspo_stair
pub fn lspo_stair(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    l_create_stairway(lua, world, args, false)
}

/// C `lspo_ladder(L)`: `des.ladder`, as `des.stair`.
// C: sp_lev.c lspo_ladder
pub fn lspo_ladder(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    l_create_stairway(lua, world, args, true)
}

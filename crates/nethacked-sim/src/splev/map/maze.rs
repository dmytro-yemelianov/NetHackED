//! C `sp_lev.c`: the maze round a map, the drawbridge and the gas clouds of a level file.

use nethacked_lua::{Error, Lua, Value};

use crate::monmove::isok;
use crate::splev::lua::args::{
    field, get_table_boolean_opt, get_table_int_opt, get_table_mapchr_opt, get_table_option,
    lcheck_param_table, nhl_error,
};
use crate::splev::lua::coord::{get_table_xy_or_coord, sp_coord_pack};
use crate::splev::lua::location::{square, ANY_LOC, DRY, HOT, WET};
use crate::splev::lua::mapchr::{tile_of_typ, DOOR, ROOM};
use crate::splev::selection::lua::l_selection_check;
use crate::world::SimulationWorld;

/// C `W_NORTH`, `W_SOUTH`, `W_EAST`, `W_WEST` and `W_RANDOM` (sp_lev.h).
const W_NORTH: i32 = 1;
const W_SOUTH: i32 = 2;
const W_EAST: i32 = 4;
const W_WEST: i32 = 8;
const W_RANDOM: i32 = -1;
/// C `CORR` (rm.h).
const CORR: i8 = 24;

impl SimulationWorld {
    /// One `W_*` bit.
    // C: sp_lev.c random_wdir
    pub fn random_wdir(&mut self) -> i32 {
        const WDIRS: [i32; 4] = [W_NORTH, W_SOUTH, W_EAST, W_WEST];
        WDIRS[self.rn2(4) as usize]
    }

    /// C `levl[x][y].typ = typ; levl[x][y].flags = 0`.
    fn carve(&mut self, x: i32, y: i32, typ: i8) {
        if let (Some(c), Some(tile)) = (square(x, y), tile_of_typ(typ)) {
            self.level.set_tile(c, tile);
            self.level.set_wall_info(c, 0);
        }
    }

    /// The maze from the square beside `x`, `y` on the side `dir`; its paths are at odd
    /// columns and rows.
    // C: sp_lev.c lspo_mazewalk
    fn mazewalk(&mut self, (mut x, mut y): (i32, i32), dir: i32, ftyp: i8) {
        match dir {
            W_NORTH => y -= 1,
            W_SOUTH => y += 1,
            W_EAST => x += 1,
            _ => x -= 1,
        }
        if self.levl_typ(x, y) != DOOR {
            self.carve(x, y, ftyp);
        }
        if x % 2 == 0 {
            x += if dir == W_EAST { 1 } else { -1 };
            // no need for a look at doors: it is out of the map
            self.carve(x, y, ftyp);
        }
        if y % 2 == 0 {
            y += if dir == W_SOUTH { 1 } else { -1 };
        }
        self.walkfrom(x, y, ftyp.into());
    }
}

/// C `lspo_mazewalk(L)`: `des.mazewalk`.
// C: sp_lev.c lspo_mazewalk
pub fn lspo_mazewalk(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    const MWDIRS: [&str; 5] = ["north", "south", "east", "west", "random"];
    const MWDIRS2I: [i32; 5] = [W_NORTH, W_SOUTH, W_EAST, W_WEST, W_RANDOM];
    world.create_des_coder();
    let (mut ftyp, mut stocked) = (ROOM, true);
    let (mx, my, dir) = if let [x, y, dir] = args.as_slice() {
        let (x, y) = (lua.check_int(Some(x), 1)?, lua.check_int(Some(y), 2)?);
        let dir = lua.check_option(Some(dir), 3, Some("random"), &MWDIRS)?;
        (x, y, MWDIRS2I[dir])
    } else {
        lcheck_param_table(lua, &mut args)?;
        let (x, y) = get_table_xy_or_coord(lua, &args)?;
        ftyp = get_table_mapchr_opt(lua, world, &args, "typ", ROOM)?;
        stocked = get_table_boolean_opt(lua, &args, "stocked", 1)? != 0;
        let dir = get_table_option(lua, &args, "dir", Some("random"), &MWDIRS)?;
        (x, y, MWDIRS2I[dir])
    };
    let at = world.get_location_coord(ANY_LOC, world.coder_croom(), sp_coord_pack(mx, my));
    if isok(at.0, at.1).is_none() {
        return Err(nhl_error(lua, "mazewalk coord not ok"));
    }
    if ftyp < 1 {
        ftyp = if world.level.flags.corrmaze {
            CORR
        } else {
            ROOM
        };
    }
    let dir = match dir {
        W_RANDOM => world.random_wdir(),
        dir => dir,
    };
    world.mazewalk(at, dir, ftyp);
    if stocked {
        world.fill_empty_maze();
    }
    Ok(Vec::new())
}

/// C `lspo_drawbridge(L)`: `des.drawbridge`.
// C: sp_lev.c lspo_drawbridge
pub fn lspo_drawbridge(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    const MWDIRS: [&str; 5] = ["north", "south", "west", "east", "random"];
    // C's DB_NORTH, DB_SOUTH, DB_WEST, DB_EAST (rm.h) and -1
    const MWDIRS2I: [i32; 5] = [0, 1, 3, 2, -1];
    const DBOPENS: [&str; 3] = ["open", "closed", "random"];
    world.create_des_coder();
    lcheck_param_table(lua, &mut args)?;
    let (mx, my) = get_table_xy_or_coord(lua, &args)?;
    let dir = MWDIRS2I[get_table_option(lua, &args, "dir", Some("random"), &MWDIRS)?];
    let state = get_table_option(lua, &args, "state", Some("random"), &DBOPENS)?;
    let crd = sp_coord_pack(mx, my);
    let (x, y) = world.get_location_coord(DRY | WET | HOT, world.coder_croom(), crd);
    // as C, which looks at the file's numbers and not at the square they mean
    if isok(mx as i32, my as i32).is_none() {
        return Err(nhl_error(lua, "drawbridge coord not ok"));
    }
    let db_open = match state {
        0 => true,
        1 => false,
        _ => world.rn2(2) == 0,
    };
    // not modelled: impossible("Cannot create drawbridge.") (interface, M8)
    world.create_drawbridge(x, y, dir, db_open);
    if let Some(c) = square(x, y) {
        world.making_mut().splev_map[c.x][c.y] = true;
    }
    Ok(Vec::new())
}

/// C `lspo_gas_cloud(L)`: `des.gas_cloud`.
// C: sp_lev.c lspo_gas_cloud
pub fn lspo_gas_cloud(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    if !matches!(args.as_slice(), [Value::Table(_)]) {
        return Err(nhl_error(lua, "wrong parameters"));
    }
    let (x, y) = get_table_xy_or_coord(lua, &args)?;
    let sel = if (x, y) == (-1, -1) {
        let sel = field(lua, &args, "selection");
        Some(l_selection_check(lua, &[sel], 1)?.clone())
    } else {
        None
    };
    let damage = get_table_int_opt(lua, &args, "damage", 0)?;
    let ttl = get_table_int_opt(lua, &args, "ttl", -2)?;
    let reg = world.with_events(|world, events| match sel {
        Some(mut sel) => Some(world.create_gas_cloud_selection(&mut sel, damage, events)),
        // as C, the file's numbers and not the map's
        None => {
            square(x as i32, y as i32).and_then(|at| world.create_gas_cloud(at, 1, damage, events))
        }
    });
    if let Some(reg) = reg.filter(|_| ttl > -2) {
        world.level.regions[reg].ttl = ttl.into();
    }
    Ok(Vec::new())
}

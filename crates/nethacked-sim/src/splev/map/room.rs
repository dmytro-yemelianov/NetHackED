//! C `sp_lev.c` `lspo_region`: an area of a level that is lit, or is a room.

use nethacked_dungeon::room::{rtype::OROOM, MAXNROFROOMS, ROOMOFFSET};
use nethacked_lua::{Error, Lua, Value};
use nethacked_types::{Tile, COLNO, ROWNO};

use crate::splev::frame::SpRegion;
use crate::splev::lua::args::{
    field, get_table_boolean_opt, get_table_int_opt, lcheck_param_table, nhl_error,
};
use crate::splev::lua::coord::get_table_coords_or_region;
use crate::splev::lua::location::{square, ANY_LOC};
use crate::splev::selection::lua::l_selection_check;
use crate::splev::thing::{get_table_roomtype_opt, l_push_mkroom_table};
use crate::world::SimulationWorld;

/// C `W_ANY` (sp_lev.h).
const W_ANY: i32 = 0xf;

/// The fields of `des.region`'s table.
struct RegionArgs {
    needfill: i8,
    irregular: bool,
    joined: bool,
    arrival_room: bool,
    rtype: i8,
    rlit: i32,
    area: [i32; 4],
}

impl RegionArgs {
    // C: sp_lev.c lspo_region
    fn read(lua: &mut Lua<SimulationWorld>, args: &[Value]) -> Result<Self, Error> {
        let given = Self {
            needfill: get_table_int_opt(lua, args, "filled", 0)? as i8,
            irregular: get_table_boolean_opt(lua, args, "irregular", 0)? != 0,
            joined: get_table_boolean_opt(lua, args, "joined", 1)? != 0,
            arrival_room: get_table_boolean_opt(lua, args, "arrival_room", 0)? != 0,
            rtype: get_table_roomtype_opt(lua, args, "type", OROOM.into())? as i8,
            rlit: get_table_int_opt(lua, args, "lit", -1)?,
            area: get_table_coords_or_region(lua, args)?,
        };
        if given.area == [-1; 4] {
            return Err(nhl_error(lua, "region needs region"));
        }
        Ok(given)
    }
}

/// `des.region(selection, "lit")`: a lit selection lights the walls round it too.
// C: sp_lev.c lspo_region
fn light_selection(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    args: &[Value],
) -> Result<Vec<Value>, Error> {
    let mut sel = l_selection_check(lua, args, 1)?.selection_clone();
    let lit = lua.check_option(args.get(1), 2, Some("lit"), &["unlit", "lit"])? != 0;
    if lit {
        sel.selection_do_grow(W_ANY);
    }
    sel.selection_iterate(&mut |x, y| world.sel_set_lit(x, y, lit));
    Ok(Vec::new())
}

/// C `lspo_region(L)`: `des.region`.
// C: sp_lev.c lspo_region
pub fn lspo_region(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    match args.len() {
        0 | 1 => lcheck_param_table(lua, &mut args)?,
        2 => return light_selection(lua, world, &args),
        _ => return Err(nhl_error(lua, "Wrong parameters")),
    }
    let given = RegionArgs::read(lua, &args)?;
    let lit = world.litstate_rnd(given.rlit);
    let [x1, y1, x2, y2] = given.area;
    let (x1, y1) = world.get_location((x1, y1), ANY_LOC, None);
    let (x2, y2) = world.get_location((x2, y2), ANY_LOC, None);
    // a rectangle that is only to be lit makes no room
    let room_not_needed = given.rtype == OROOM
        && !given.irregular
        && !given.arrival_room
        && !world.making_mut().in_mk_themerooms;
    // not modelled: impossible("Too many rooms on new level!") (interface, M8)
    if room_not_needed || world.level.rooms.len() >= MAXNROFROOMS {
        #[rustfmt::skip]
        let area = SpRegion { x1, y1, x2, y2, rlit: lit.into(), ..SpRegion::default() };
        world.light_region(&area);
        return Ok(Vec::new());
    }
    let troom = world.add_region_room([x1, y1, x2, y2], lit, &given);
    let coder = world.coder_mut();
    if coder.n_subroom > 1 {
        // not modelled: impossible("region as subroom") (interface, M8)
        return Ok(Vec::new());
    }
    let n = coder.n_subroom as usize;
    coder.tmproomlist[n] = Some(troom);
    coder.failed_room[n] = false;
    coder.n_subroom += 1;
    world.update_croom();
    let contents = field(lua, &args, "contents");
    if matches!(contents, Value::Function(_)) {
        if let Some(room) = world.svr_room(troom).copied() {
            let table = l_push_mkroom_table(lua, &room)?;
            lua.call(world, &contents, vec![table])?;
        }
    }
    world.spo_endroom();
    world.add_doors_to_room(troom);
    Ok(Vec::new())
}

impl SimulationWorld {
    /// The room of `des.region`, whose index is given back; special rooms are filled later.
    // C: sp_lev.c lspo_region
    fn add_region_room(&mut self, area: [i32; 4], lit: bool, given: &RegionArgs) -> usize {
        let troom = self.level.rooms.len();
        let [x1, y1, x2, y2] = area;
        if given.irregular {
            let rmno = troom as i32 + i32::from(ROOMOFFSET);
            self.mklev_globals.smeq[troom] = troom as i8;
            self.flood_fill_rm(x1, y1, rmno, lit, true);
            let bounds = self.flooded_bounds(x1, y1, rmno);
            self.add_room(bounds, false, given.rtype, true);
        } else {
            self.add_room((x1, y1, x2, y2), lit, given.rtype, true);
        }
        let room = &mut self.level.rooms[troom];
        room.needfill = given.needfill;
        room.needjoining = given.joined;
        if given.irregular {
            *room = room.with_dark(!lit);
            room.irregular = true;
        } else {
            self.topologize(troom);
        }
        troom
    }

    /// C's `gm.min_rx`, `gm.min_ry`, `gm.max_rx`, `gm.max_ry` after the flood from `x`, `y`:
    /// the box of the floor it gave the room's number, and of where it began.
    // C: mkmap.c flood_fill_rm
    fn flooded_bounds(&self, x: i32, y: i32, rmno: i32) -> (i32, i32, i32, i32) {
        let mut b = (x, y, x, y);
        for (x, y) in (1..COLNO as i32).flat_map(|x| (0..ROWNO as i32).map(move |y| (x, y))) {
            let sq = square(x, y).map(|c| self.level.sq(c));
            // the walls round it have the number too, and are an edge
            if sq.is_some_and(|sq| !sq.edge && i32::from(sq.roomno) == rmno) {
                b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
            }
        }
        b
    }

    /// The room gets the doors in it and in its walls. `croom` is an index of `svr.rooms`.
    // C: sp_lev.c add_doors_to_room
    pub fn add_doors_to_room(&mut self, croom: usize) {
        let Some(room) = self.svr_room(croom).copied() else {
            return;
        };
        // C's lx - 1 to hx + 1: the engine's rooms have their walls in them
        for x in room.x1 as i32..=room.x2 as i32 {
            for y in room.y1 as i32..=room.y2 as i32 {
                let tile = square(x, y).map(|c| self.level.get_tile(c));
                if matches!(tile, Some(Tile::Door { .. } | Tile::SecretDoor { .. })) {
                    self.maybe_add_door(x, y, croom);
                }
            }
        }
        for &sub in &room.sbrooms[..room.nsubrooms.max(0) as usize] {
            self.add_doors_to_room(MAXNROFROOMS + 1 + sub as usize);
        }
    }
}

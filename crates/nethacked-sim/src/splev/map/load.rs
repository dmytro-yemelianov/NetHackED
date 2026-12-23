//! C `sp_lev.c` `lspo_map`: a map drawn in the file, laid on the level.

use nethacked_lua::{Error, Lua, Value};
use nethacked_types::{COLNO, ROWNO};

use super::MapFragment;
use crate::monmove::isok;
use crate::splev::lua::args::{
    field, get_table_boolean_opt, get_table_option, get_table_str, lcheck_param_table, nhl_error,
};
use crate::splev::lua::coord::get_table_xy_or_coord;
use crate::splev::lua::location::{square, X_MAZE_MAX, Y_MAZE_MAX};
use crate::splev::lua::mapchr::{MAX_TYPE, STONE};
use crate::splev::selection::lua::l_selection_push_copy;
use crate::splev::selection::Selection;
use crate::splev::thing::l_push_wid_hei_table;
use crate::world::SimulationWorld;

/// C `SPLEV_LEFT` to `SPLEV_RIGHT` and `TOP`, `BOTTOM` (sp_lev.c), and -1 of `none`.
pub(in crate::splev) const SPLEV_LEFT: i32 = 1;
pub(in crate::splev) const SPLEV_H_LEFT: i32 = 2;
pub(in crate::splev) const SPLEV_CENTER: i32 = 3;
pub(in crate::splev) const SPLEV_H_RIGHT: i32 = 4;
pub(in crate::splev) const SPLEV_RIGHT: i32 = 5;
pub(in crate::splev) const TOP: i32 = 1;
pub(in crate::splev) const BOTTOM: i32 = 5;
const NOWHERE: i32 = -1;

/// Where a map goes.
struct MapPlace {
    lr: i32,
    tb: i32,
    /// C's `ox` and `oy`: as the file gives them.
    ox: i32,
    oy: i32,
    /// C's `x` and `y`: a try that fails leaves the square that was in the way in them.
    x: i32,
    y: i32,
}

impl MapPlace {
    fn new(lr: i32, tb: i32, (x, y): (i64, i64)) -> Self {
        let (x, y) = (x as i32, y as i32);
        let (ox, oy) = (x, y);
        #[rustfmt::skip]
        return Self { lr, tb, ox, oy, x, y };
    }
}

/// The arguments of `des.map`.
struct MapArgs {
    mf: Option<MapFragment>,
    place: MapPlace,
    lit: bool,
    contents: Option<Value>,
}

/// One string, or a table.
// C: sp_lev.c lspo_map
fn map_args(lua: &mut Lua<SimulationWorld>, args: &mut Vec<Value>) -> Result<MapArgs, Error> {
    const LEFT_OR_RIGHT: [&str; 6] = ["left", "half-left", "center", "half-right", "right", "none"];
    const L_OR_R2I: [i32; 6] = [
        SPLEV_LEFT,
        SPLEV_H_LEFT,
        SPLEV_CENTER,
        SPLEV_H_RIGHT,
        SPLEV_RIGHT,
        NOWHERE,
    ];
    const TOP_OR_BOT: [&str; 4] = ["top", "center", "bottom", "none"];
    const T_OR_B2I: [i32; 4] = [TOP, SPLEV_CENTER, BOTTOM, NOWHERE];
    if let [text @ Value::Str(_)] = args.as_slice() {
        let text = lua.check_str(Some(text), 1)?;
        return Ok(MapArgs {
            mf: MapFragment::mapfrag_fromstr(&String::from_utf8_lossy(&text)),
            place: MapPlace::new(SPLEV_CENTER, SPLEV_CENTER, (-1, -1)),
            lit: false,
            contents: None,
        });
    }
    lcheck_param_table(lua, args)?;
    let lr = L_OR_R2I[get_table_option(lua, args, "halign", Some("none"), &LEFT_OR_RIGHT)?];
    let tb = T_OR_B2I[get_table_option(lua, args, "valign", Some("none"), &TOP_OR_BOT)?];
    let place = MapPlace::new(lr, tb, get_table_xy_or_coord(lua, args)?);
    let text = get_table_str(lua, args, "map")?;
    let lit = get_table_boolean_opt(lua, args, "lit", 0)? != 0;
    let contents = field(lua, args, "contents");
    Ok(MapArgs {
        mf: MapFragment::mapfrag_fromstr(&text),
        place,
        lit,
        contents: matches!(contents, Value::Function(_)).then_some(contents),
    })
}

/// C `lspo_map(L)`: `des.map([[...]])` or `des.map({ map = [[...]], ... })` gives the
/// selection of the squares the map set.
// C: sp_lev.c lspo_map
pub fn lspo_map(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    if world.themeroom_has_failed() {
        return Ok(Vec::new());
    }
    let mut given = map_args(lua, &mut args)?;
    let Some(mf) = &given.mf else {
        return Err(nhl_error(lua, "Map data error"));
    };
    let mut sel = Selection::selection_new();
    if !world.lay_map(mf, &mut given.place, given.lit, &mut sel) {
        let error = "Map requires either x,y or halign,valign params";
        return Err(nhl_error(lua, error));
    }
    if world.themeroom_has_failed() {
        // the tries moved xstart and ystart
        world.reset_xystart_size();
    } else if let Some(contents) = given.contents {
        let making = world.making_mut();
        let size = l_push_wid_hei_table(lua, making.xsize, making.ysize)?;
        lua.call(world, &contents, vec![size])?;
        world.reset_xystart_size();
    }
    Ok(vec![l_selection_push_copy(lua, &sel)?])
}

impl SimulationWorld {
    fn themeroom_has_failed(&mut self) -> bool {
        let making = self.making_mut();
        making.in_mk_themerooms && making.themeroom_failed
    }

    /// `lspo_map` from `redo_maploc` to `skipmap`: false when the file does not say where. A
    /// themed room that finds no place in 100 tries has failed.
    // C: sp_lev.c lspo_map
    fn lay_map(
        &mut self,
        mf: &MapFragment,
        at: &mut MapPlace,
        lit: bool,
        sel: &mut Selection,
    ) -> bool {
        let mut tryct = 0;
        loop {
            let making = self.making_mut();
            (making.xsize, making.ysize) = (mf.wid, mf.hei);
            if at.lr != NOWHERE || at.tb != NOWHERE {
                self.align_map(at.lr, at.tb);
            } else if !self.map_at_place(mf, at) {
                return false;
            }
            if !self.map_rows_fit() {
                self.making_mut().themeroom_failed = true;
                return true;
            }
            let making = self.making_mut();
            if making.xsize <= 1 && making.ysize <= 1 {
                self.reset_xystart_size();
                return true;
            }
            if making.in_mk_themerooms {
                if let Some(taken) = self.map_overwrites(mf) {
                    (at.x, at.y) = taken;
                    tryct += 1;
                    if tryct <= 100 && (at.lr == NOWHERE || at.tb == NOWHERE) {
                        continue;
                    }
                    self.making_mut().themeroom_failed = true;
                    return true;
                }
            }
            self.load_map(mf, lit, sel);
            return true;
        }
    }

    /// The map starts at `x`, `y`, in a room of the room's; a themed room draws what is not
    /// given. False when that is no square.
    // C: sp_lev.c lspo_map
    fn map_at_place(&mut self, mf: &MapFragment, at: &mut MapPlace) -> bool {
        let croom = self.coder_croom().and_then(|croom| self.svr_room(croom));
        let croom = croom.copied();
        if self.making_mut().in_mk_themerooms {
            if at.ox == -1 {
                at.x = match &croom {
                    Some(croom) => (self.somex(croom) - mf.wid).max(1),
                    None => 1 + self.rn2((COLNO as i32 - 1 - mf.wid).max(0) as u32) as i32,
                };
            }
            if at.oy == -1 {
                at.y = match &croom {
                    Some(croom) => (self.somey(croom) - mf.hei).max(1),
                    None => self.rn2((ROWNO as i32 - mf.hei).max(0) as u32) as i32,
                };
            }
        }
        if isok(at.x, at.y).is_none() {
            return false;
        }
        let making = self.making_mut();
        (making.xstart, making.ystart) = (at.x, at.y);
        if let Some(croom) = croom {
            // C's lx..hx, ly..hy: the engine's rooms have their walls in them
            let (lx, ly) = (croom.x1 as i32 + 1, croom.y1 as i32 + 1);
            making.xstart += lx;
            making.ystart += ly;
            making.xsize = mf.wid.min(croom.x2 as i32 - 1 - lx);
            making.ysize = mf.hei.min(croom.y2 as i32 - 1 - ly);
        }
        true
    }

    /// The map starts where `halign` and `valign` say, at an odd column and row.
    // C: sp_lev.c lspo_map
    fn align_map(&mut self, lr: i32, tb: i32) {
        let making = self.making_mut();
        let spare = X_MAZE_MAX - 2 - making.xsize;
        match lr {
            SPLEV_LEFT if making.splev_init_present => making.xstart = 1,
            SPLEV_LEFT => making.xstart = 3,
            SPLEV_H_LEFT => making.xstart = 2 + spare / 4,
            SPLEV_CENTER => making.xstart = 2 + spare / 2,
            SPLEV_H_RIGHT => making.xstart = 2 + spare * 3 / 4,
            SPLEV_RIGHT => making.xstart = X_MAZE_MAX - making.xsize - 1,
            _ => {}
        }
        match tb {
            TOP => making.ystart = 3,
            SPLEV_CENTER => making.ystart = 2 + (Y_MAZE_MAX - 2 - making.ysize) / 2,
            BOTTOM => making.ystart = Y_MAZE_MAX - making.ysize - 1,
            _ => {}
        }
        making.xstart += i32::from(making.xstart % 2 == 0);
        making.ystart += i32::from(making.ystart % 2 == 0);
    }

    /// Moves the start of a map with too many rows; false for a themed room, which does not.
    // C: sp_lev.c lspo_map
    fn map_rows_fit(&mut self) -> bool {
        let making = self.making_mut();
        let rows = ROWNO as i32;
        let outside = |ystart: i32, ysize: i32| ystart < 0 || ystart + ysize > rows;
        if outside(making.ystart, making.ysize) {
            if making.in_mk_themerooms {
                return false;
            }
            making.ystart += if making.ystart > 0 { -2 } else { 2 };
            if making.ysize == rows || outside(making.ystart, making.ysize) {
                making.ystart = 0;
            }
        }
        true
    }

    /// The first square of the map or round it that a themed room may not take: one off the
    /// level, of a room, or with terrain that the map has not there.
    // C: sp_lev.c lspo_map
    fn map_overwrites(&mut self, mf: &MapFragment) -> Option<(i32, i32)> {
        let making = self.making_mut();
        let (xstart, ystart) = (making.xstart, making.ystart);
        let (xend, yend) = (xstart + making.xsize, ystart + making.ysize);
        let columns = xstart - 1..xend.min(COLNO as i32) + 1;
        let rows = ystart - 1..yend.min(ROWNO as i32) + 1;
        let mut squares = rows.flat_map(|y| columns.clone().map(move |x| (x, y)));
        squares.find(|&(x, y)| {
            let Some(c) = isok(x, y) else {
                return true;
            };
            let typ = self.level.get_tile(c).typ() as i8;
            let round = !(xstart..xend).contains(&x) || !(ystart..yend).contains(&y);
            let mptyp = if round {
                STONE
            } else {
                mf.mapfrag_get(x - xstart, y - ystart)
            };
            mptyp < MAX_TYPE && ((typ != STONE && typ != mptyp) || self.level.roomno(c) != 0)
        })
    }

    /// The map becomes the level's; `x` in it leaves a square as it is.
    // C: sp_lev.c lspo_map
    fn load_map(&mut self, mf: &MapFragment, lit: bool, sel: &mut Selection) {
        let making = self.making_mut();
        let (xstart, ystart) = (making.xstart, making.ystart);
        let xend = (xstart + making.xsize).min(COLNO as i32);
        let yend = (ystart + making.ysize).min(ROWNO as i32);
        for (y, x) in (ystart..yend).flat_map(|y| (xstart..xend).map(move |x| (y, x))) {
            // INVALID_TYPE too
            let mptyp = mf.mapfrag_get(x - xstart, y - ystart);
            let Some(c) = square(x, y).filter(|_| mptyp < MAX_TYPE) else {
                continue;
            };
            // C's `flags = 0` is of the walls here; a tile that is set has its own flags 0
            self.level.set_wall_info(c, 0);
            if let Some(sq) = self.level.sq.get_mut(&c) {
                (sq.horizontal, sq.roomno, sq.edge) = (false, 0, false);
            }
            self.making_mut().splev_map[c.x][c.y] = true;
            sel.selection_setpoint(x, y, 1);
            self.sel_set_ter(x, y, mptyp, i32::from(lit));
        }
    }
}

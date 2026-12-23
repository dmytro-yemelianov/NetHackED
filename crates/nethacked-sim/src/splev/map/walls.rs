//! C `sp_lev.c`: walls that cannot be dug or passed (`des.non_diggable`, `des.non_passwall`,
//! `des.wall_property`).

use nethacked_dungeon::{W_NONDIGGABLE, W_NONPASSWALL};
use nethacked_lua::{Error, Lua, Value};
use nethacked_types::{Tile, COLNO, ROWNO};

use crate::splev::lua::args::{get_table_option, lcheck_param_table};
use crate::splev::lua::coord::get_table_coords_or_region;
use crate::splev::lua::location::{square, ANY_LOC};
use crate::splev::selection::lua::l_selection_check;
use crate::splev::selection::Selection;
use crate::world::SimulationWorld;

impl SimulationWorld {
    // C: sp_lev.c sel_set_wall_property
    fn sel_set_wall_property(&mut self, x: i32, y: i32, prop: u8) {
        let Some(c) = square(x, y) else {
            return;
        };
        let tile = self.level.get_tile(c);
        // C's IS_TREE takes the stone of an arboreal level too, which IS_STWALL has already
        if tile.is_stwall() || matches!(tile, Tile::Tree { .. } | Tile::IronBars) {
            let info = self.level.wall_info(c);
            self.level.set_wall_info(c, info | prop);
        }
    }

    // C: sp_lev.c set_wall_property
    fn set_wall_property(&mut self, (x1, y1): (i32, i32), (x2, y2): (i32, i32), prop: u8) {
        for y in y1.max(0)..=y2.min(ROWNO as i32 - 1) {
            for x in x1.max(1)..=x2.min(COLNO as i32 - 1) {
                self.sel_set_wall_property(x, y, prop);
            }
        }
    }
}

/// C `lspo_wall_property(L)`: `des.wall_property`.
// C: sp_lev.c lspo_wall_property
pub fn lspo_wall_property(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    const WPROPS: [&str; 2] = ["nondiggable", "nonpasswall"];
    const WPROP2I: [u8; 2] = [W_NONDIGGABLE, W_NONPASSWALL];
    world.create_des_coder();
    lcheck_param_table(lua, &mut args)?;
    let mut at = get_table_coords_or_region(lua, &args)?;
    let prop = get_table_option(lua, &args, "property", Some("nondiggable"), &WPROPS)?;
    let making = world.making_mut();
    let whole = [
        making.xstart - 1,
        making.ystart - 1,
        making.xstart + making.xsize + 1,
        making.ystart + making.ysize + 1,
    ];
    for (value, default) in at.iter_mut().zip(whole) {
        if *value == -1 {
            *value = default;
        }
    }
    let from = world.get_location((at[0], at[1]), ANY_LOC, None);
    let to = world.get_location((at[2], at[3]), ANY_LOC, None);
    world.set_wall_property(from, to, WPROP2I[prop]);
    Ok(Vec::new())
}

/// The walls of the selection, or of the whole level when none is given.
// C: sp_lev.c set_wallprop_in_selection
fn set_wallprop_in_selection(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    args: &[Value],
    prop: u8,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    let sel = match args.len() {
        0 => {
            let mut sel = Selection::selection_new();
            sel.selection_clear(1);
            sel
        }
        1 => l_selection_check(lua, args, 1)?.clone(),
        _ => return Ok(Vec::new()),
    };
    sel.selection_iterate(&mut |x, y| world.sel_set_wall_property(x, y, prop));
    Ok(Vec::new())
}

/// C `lspo_non_diggable(L)`: `des.non_diggable`.
// C: sp_lev.c lspo_non_diggable
pub fn lspo_non_diggable(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    set_wallprop_in_selection(lua, world, &args, W_NONDIGGABLE)
}

/// C `lspo_non_passwall(L)`: `des.non_passwall`.
// C: sp_lev.c lspo_non_passwall
pub fn lspo_non_passwall(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    set_wallprop_in_selection(lua, world, &args, W_NONPASSWALL)
}

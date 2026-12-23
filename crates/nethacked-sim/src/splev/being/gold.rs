//! `des.gold`.

use nethacked_lua::{Error, Value};

use super::monster::DRY;
use super::{packed, State};
use crate::splev::lua::args::{get_table_int_opt, lcheck_param_table, nhl_error};
use crate::splev::lua::coord::{get_coord, get_table_xy_or_coord};
use crate::splev::lua::location::square;
use crate::world::SimulationWorld;

/// `des.gold(500, 3, 5)`, `des.gold(500, {5, 6})`,
/// `des.gold({ amount = 500, x = 2, y = 5 })` and `des.gold()`.
// C: sp_lev.c lspo_gold
pub fn lspo_gold(
    lua: &mut State,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    let (amount, at) = match args.as_slice() {
        [amount, x, y] => {
            let amount = lua.check_int(Some(amount), 1)?;
            let x = lua.check_int(Some(x), 2)?;
            (amount, (x, lua.check_int(Some(y), 3)?))
        }
        [amount, at @ Value::Table(_)] => {
            let amount = lua.check_int(Some(amount), 1)?;
            // C leaves its variables unset for a table that is no place, an error here
            (amount, get_coord(lua, at)?.unwrap_or((-1, -1)))
        }
        [] | [Value::Table(_)] => {
            lcheck_param_table(lua, &mut args)?;
            let amount = get_table_int_opt(lua, &args, "amount", -1)?;
            (amount.into(), get_table_xy_or_coord(lua, &args)?)
        }
        _ => return Err(nhl_error(lua, "Wrong parameters")),
    };
    let croom = world.coder_croom();
    let (x, y) = world.get_location_coord(DRY, croom, packed(at));
    let amount = match u32::try_from(amount) {
        Ok(amount) => amount,
        Err(_) => world.rnd(200),
    };
    if let Some(at) = square(x, y) {
        world.mkgold(amount, at);
    }
    Ok(Vec::new())
}

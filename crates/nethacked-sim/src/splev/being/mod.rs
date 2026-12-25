//! C `sp_lev.c`: the monsters, objects and gold of a level file.

mod align;
mod appear;
mod gold;
mod monster;
mod monster_table;
mod mplayer;
mod object;
mod object_name;
mod object_table;
mod prize;
mod readers;

pub(crate) use object_name::def_char_to_objclass;

use nethacked_data::symbols::MONSTER_CLASS_SYMS;
use nethacked_lua::{Error, Lua, Value};

use crate::splev::lua::HostFns;
use crate::world::SimulationWorld;

pub use align::{get_table_align, AM_SPLEV_RANDOM};
pub use gold::lspo_gold;
pub use monster::DRY;
pub use monster_table::lspo_monster;
pub use object_table::{get_table_objclass, get_table_objtype, lspo_object};

type State = Lua<SimulationWorld>;

/// This card's functions of the table `des`, by the name a level file calls them with.
// C: sp_lev.c nhl_functions
pub const DES: HostFns = &[
    ("monster", lspo_monster),
    ("object", lspo_object),
    ("gold", lspo_gold),
];

/// The monster class of the letter; C's `def_char_to_monclass(c) != MAXMCLASSES`.
// C: drawing.c def_char_to_monclass
fn is_monclass(c: char) -> bool {
    MONSTER_CLASS_SYMS.iter().any(|sym| sym.symbol == c)
}

/// The only character of a class's text; `None` (C's -1) for any other text.
fn one_letter(s: &str) -> Option<char> {
    match s.as_bytes() {
        [c] => Some(char::from(*c)),
        _ => None,
    }
}

/// The arguments that are a name with or without a place, as `des.monster` and `des.object`
/// take them: the name, and the place or -1, -1.
fn named_at(lua: &State, args: &[Value]) -> Result<(String, (i64, i64)), Error> {
    let name = lua.check_str(args.first(), 1)?;
    let at = match args {
        [_, at @ Value::Table(_)] => {
            crate::splev::lua::coord::get_coord(lua, at)?.unwrap_or((-1, -1))
        }
        [_, x, y] => (lua.check_int(Some(x), 2)?, lua.check_int(Some(y), 3)?),
        _ => (-1, -1),
    };
    Ok((String::from_utf8_lossy(&name).into_owned(), at))
}

/// C's `coord` of a monster, an object or gold: packed, by chance for -1, -1.
fn packed((x, y): (i64, i64)) -> i64 {
    use crate::splev::lua::coord::{sp_coord_pack, sp_coord_pack_random};
    match (x, y) {
        (-1, -1) => sp_coord_pack_random(0),
        _ => sp_coord_pack(x, y),
    }
}

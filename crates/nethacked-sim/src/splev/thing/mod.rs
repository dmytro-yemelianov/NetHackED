//! C `sp_lev.c`: the rooms, doors, stairs, traps and features of a level file. L3's.

use crate::splev::lua::HostFns;

mod altar;
mod corridor;
mod door;
mod furniture;
mod kind;
mod room;
mod stair;
mod trap;
mod trapname;

pub use altar::lspo_altar;
pub use corridor::{lspo_corridor, lspo_random_corridors};
pub use door::lspo_door;
pub use furniture::{lspo_engraving, lspo_feature, lspo_grave};
pub use kind::{
    get_mkroom_name, get_table_roomtype_opt, l_push_mkroom_table, l_push_wid_hei_table,
};
pub use room::lspo_room;
pub use stair::{lspo_ladder, lspo_stair};
pub use trap::lspo_trap;
pub use trapname::{get_trapname_bytype, TRAP_TYPES};

/// This card's functions of the table `des`, by the name a level file calls them with.
// C: sp_lev.c nhl_functions
pub const DES: HostFns = &[
    ("altar", lspo_altar),
    ("corridor", lspo_corridor),
    ("door", lspo_door),
    ("engraving", lspo_engraving),
    ("feature", lspo_feature),
    ("grave", lspo_grave),
    ("ladder", lspo_ladder),
    ("random_corridors", lspo_random_corridors),
    ("room", lspo_room),
    ("stair", lspo_stair),
    ("trap", lspo_trap),
];

/// C's `(x == -1 && y == -1) ? SP_COORD_PACK_RANDOM(0) : SP_COORD_PACK(x, y)`.
fn packed(x: i64, y: i64) -> i64 {
    use crate::splev::lua::coord::{sp_coord_pack, sp_coord_pack_random};
    match (x, y) {
        (-1, -1) => sp_coord_pack_random(0),
        _ => sp_coord_pack(x, y),
    }
}

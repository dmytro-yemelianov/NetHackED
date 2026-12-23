//! C `sp_lev.c`: the map of a level file and the areas on it. L2's.

use crate::splev::lua::HostFns;

mod arrival;
mod fragment;
mod load;
mod maze;
mod room;
mod terrain;
mod walls;

pub use arrival::{lspo_exclusion, lspo_levregion, lspo_teleport_region};
pub use fragment::MapFragment;
pub use load::lspo_map;
pub(super) use load::{
    BOTTOM, SPLEV_CENTER, SPLEV_H_LEFT, SPLEV_H_RIGHT, SPLEV_LEFT, SPLEV_RIGHT, TOP,
};
pub use maze::{lspo_drawbridge, lspo_gas_cloud, lspo_mazewalk};
pub use room::lspo_region;
pub use terrain::{lspo_replace_terrain, lspo_terrain};
pub use walls::{lspo_non_diggable, lspo_non_passwall, lspo_wall_property};

/// This card's functions of the table `des`, by the name a level file calls them with.
// C: sp_lev.c nhl_functions
pub const DES: HostFns = &[
    ("drawbridge", lspo_drawbridge),
    ("exclusion", lspo_exclusion),
    ("gas_cloud", lspo_gas_cloud),
    ("levregion", lspo_levregion),
    ("map", lspo_map),
    ("mazewalk", lspo_mazewalk),
    ("non_diggable", lspo_non_diggable),
    ("non_passwall", lspo_non_passwall),
    ("region", lspo_region),
    ("replace_terrain", lspo_replace_terrain),
    ("teleport_region", lspo_teleport_region),
    ("terrain", lspo_terrain),
    ("wall_property", lspo_wall_property),
];

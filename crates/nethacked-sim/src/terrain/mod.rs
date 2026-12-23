//! The lane of W1, and what every lane asks of the squares and the dungeon
//! (H0).

pub(crate) mod damage;
mod drown;
mod dungeon;
mod enter;
mod floor;
mod ice;
mod lava;
mod levltyp;

pub(crate) use dungeon::dunlevs_in_dungeon;
pub(crate) use levltyp::{count_level_features, SetLit};

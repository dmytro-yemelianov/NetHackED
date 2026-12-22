//! A monster's gear: armor, the pack, weapons and what lies on the floor (C
//! worn.c, steal.c, weapon.c, mon.c). X1 wrote the seams; lane `gear` (G1, G2,
//! G3) fills the files.

mod eat;
mod light;
mod meal;
pub(crate) use meal::intrinsic_possible;
mod mimic;
mod pack;
mod pickup;
mod props;
mod saddle;
mod select;
pub(crate) mod species;
mod wear_lines;
mod wield;
mod worn;

pub(crate) use crate::mdeath::{NC_SHOW_MSG, NO_NC_FLAGS};
pub use eat::EatResult;
pub use wield::{
    NEED_AXE, NEED_HTH_WEAPON, NEED_PICK_AXE, NEED_PICK_OR_AXE, NEED_RANGED_WEAPON, NEED_WEAPON,
    NO_WEAPON_WANTED,
};

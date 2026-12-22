//! The lane of W1, and what every lane asks of the squares and the dungeon
//! (H0).

mod dungeon;
mod levltyp;
mod liquid;

pub(crate) use dungeon::dunlevs_in_dungeon;
#[allow(unused_imports)] // digactualhole (D1) and the liquids (W1) set the light
pub(crate) use levltyp::SetLit;

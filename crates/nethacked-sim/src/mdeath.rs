//! Death, growth and shape (C mon.c, mondata.c, makemon.c). X1 wrote the seams;
//! lane `death` (D1, D2) fills the files.

mod burst;
mod detach;
mod die;
mod drop;
pub(crate) mod form;
mod genocide;
mod grow;
mod save;
mod shape;
mod vampire;
mod xkilled;

pub(crate) use die::Dying;
pub use die::KilledHow;
pub(crate) use shape::sticks;
pub use shape::{NC_SHOW_MSG, NC_VIA_WAND_OR_SPELL, NO_NC_FLAGS};
pub use xkilled::{XKILL_GIVEMSG, XKILL_NOCONDUCT, XKILL_NOCORPSE, XKILL_NOMSG};

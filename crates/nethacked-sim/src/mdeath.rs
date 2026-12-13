//! Death, growth and shape (C mon.c, mondata.c, makemon.c). X1 wrote the seams;
//! lane `death` (D1, D2) fills the files.

mod detach;
mod die;
mod drop;
mod form;
mod save;
mod shape;
mod xkilled;

pub use die::KilledHow;
pub use xkilled::{XKILL_GIVEMSG, XKILL_NOCONDUCT, XKILL_NOCORPSE, XKILL_NOMSG};

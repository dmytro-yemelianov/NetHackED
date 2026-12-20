//! Where a monster may go and how it steps (C mon.c, monmove.c, track.c). X1
//! wrote the seams; lane `walk` (W1, W2) fills the files.

pub mod aggress;
mod apparxy;
pub(crate) use crate::mtravel::{RLOC_MSG, RLOC_NOMSG};
pub(crate) use apparxy::isok;
pub(crate) use reach::online2;
mod avoid;
pub mod carry;
pub mod flags;
pub mod gait;
pub mod goal;
pub mod lined;
mod reach;
pub mod resist;
mod scary;
mod step;
mod track;
pub mod traps;
pub mod wants;

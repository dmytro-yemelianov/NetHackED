//! Where a monster may go and how it steps (C mon.c, monmove.c, track.c). X1
//! wrote the seams; lane `walk` (W1, W2) fills the files.

pub mod aggress;
mod apparxy;
pub mod carry;
pub mod flags;
pub mod gait;
mod goal;
mod reach;
pub mod resist;
mod scary;
mod step;
mod track;
pub mod traps;

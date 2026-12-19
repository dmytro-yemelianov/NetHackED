//! A monster's turn: after the step, the turn itself, and monsters against
//! monsters (C monmove.c, mon.c, mhitm.c). X1 wrote the seams; lane `turn`
//! (T1, T2, P3) fills the files: `round` walks the monsters, `chug` is one
//! monster's turn, `flee`, `special`, `liquid` its parts, `swap` the hero who
//! walks into a pet.

mod chug;
mod dig;
mod dochug_tests;
mod doors;
mod fight;
pub mod flee;
mod liquid;
pub mod post;
mod round;
mod special;
pub(crate) mod swap;
mod web;

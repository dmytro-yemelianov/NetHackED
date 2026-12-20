//! The monsters' attacks on each other (C mhitm.c): `mattackm` and its
//! blows (`attack.rs`), what the hero is told of them (`hit.rs`) and their
//! damage (`damage.rs`). `failed_grab` and `rustm` (`grab.rs`) serve
//! `mhitu.c` too.

mod attack;
pub(crate) mod damage; // attk_protection serves mhitu.c and uhitm.c too
mod grab;
mod hit;
mod special;

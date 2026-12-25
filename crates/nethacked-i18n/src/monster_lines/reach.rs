//! The lines of what the hero applies to reach further (apply.c): the
//! bullwhip, the pole-weapons and the grappling hook.

mod whip;

pub(crate) use whip::whip_killer_uk;
pub use whip::{WhipBlow, WhipWrap, Yank};

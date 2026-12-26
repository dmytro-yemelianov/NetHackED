//! The lines of what the hero applies to reach further (apply.c): the
//! bullwhip, the pole-weapons and the grappling hook.

mod leader;
mod pole;
mod whip;

pub use leader::LeaderLine;
pub use pole::{HookEnd, ReachLine};
pub(crate) use whip::whip_killer_uk;
pub use whip::{WhipBlow, WhipWrap, Yank};

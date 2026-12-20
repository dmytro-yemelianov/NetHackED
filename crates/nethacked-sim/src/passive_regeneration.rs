//! The natural HP heal (C allmain.c regen_hp, ordinary form); the turn
//! step itself is `moveloop.rs` regen_hp. `Actor` and `eligible` serve the
//! legacy owner runtime.

pub(crate) fn heal(level: u32, con: i32, draw: u32) -> u32 {
    u32::from(i64::from(level) + i64::from(con) > i64::from(draw))
}

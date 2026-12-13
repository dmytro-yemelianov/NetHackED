//! A hero's blow is aimed at an armor class that a test chooses. C's
//! `find_mac` reads the armor class of the species and of what the monster
//! wears, never a number of the record (F1), so the test moves the to-hit sum
//! by `u.uhitinc` instead.
#![allow(dead_code)] // each test file uses its part

use nethacked_arena::ActorId;
use nethacked_sim::SimulationWorld;

/// From now on the hero's to-hit sum against `mon` is that against armor
/// class `ac`.
pub fn aim_at(w: &mut SimulationWorld, mon: ActorId, ac: i32) {
    let own = w.find_mac(mon);
    w.progress.uhitinc += ac - own;
}

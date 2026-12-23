//! A world that stands on C's levels: `init_dungeons` run by the test itself, and the hero's level
//! named as C names it, or by dungeon and number. The including module has `SimulationWorld` in
//! scope, so the library's own tests share this file.
//!
//! The dungeon is drawn from a generator of its own, so the world's draws stay as they were. Call
//! this before a tape is attached.

#![allow(dead_code)] // each includer uses its own part

use nethacked_arena::DLevel;
use nethacked_types::{BranchId, Coord, Tile};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::SimulationWorld;

/// The seed of the dungeon a test stands in unless it names one.
pub const DUNGEON_SEED: u64 = 1;

/// Make the dungeon of `seed` for `w`, in place of any it has.
pub fn make_dungeon(w: &mut SimulationWorld, seed: u64) {
    let rng = std::mem::replace(&mut w.rng, ChaCha8Rng::seed_from_u64(seed));
    w.init_dungeons();
    w.rng = rng;
}

/// [`make_dungeon`] of [`DUNGEON_SEED`].
pub fn made(w: &mut SimulationWorld) {
    make_dungeon(w, DUNGEON_SEED);
}

/// The special level C calls `name`, as the engine keys a level: a level of the Quest by its
/// name before the role's is put in it (`x-strt`).
pub fn level_called(w: &SimulationWorld, name: &str) -> (BranchId, usize) {
    let of_role = |proto: &str| name.starts_with("x-") && proto.ends_with(&name[1..]);
    let mut levels = w.dungeon.sp_levchn.iter();
    let level = levels.find(|l| l.proto.eq_ignore_ascii_case(name) || of_role(&l.proto));
    let lev = level.expect("a level of dungeon.lua").dlevel;
    (BranchId::ALL[lev.dnum as usize], lev.dlevel as usize)
}

/// Put `w` on the level C calls `name`, in a dungeon made if it has none. The map stays.
pub fn stand_at(w: &mut SimulationWorld, name: &str) {
    made(w);
    (w.current_branch, w.depth) = level_called(w, name);
}

/// Put `w` on level `dlevel` of `branch`, C's `d_level`, in a made dungeon. The map stays.
pub fn stand_on(w: &mut SimulationWorld, branch: BranchId, dlevel: usize) {
    made(w);
    (w.current_branch, w.depth) = (branch, dlevel);
}

/// Put `w` on C's `Invocation_lev`, the level of the vibrating square, one above the sanctum.
pub fn stand_at_invocation(w: &mut SimulationWorld) {
    stand_at(w, "sanctum");
    w.depth -= 1;
}

/// Stairs at `at` to the next level of the dungeon, up or down; up from the first level of a
/// dungeon, to the level of its branch.
pub fn stairs_at(w: &mut SimulationWorld, at: Coord, up: bool) {
    let dlevel = w.depth as i16 + if up { -1 } else { 1 };
    let dnum = w.current_branch as i16;
    let mut dest = DLevel { dnum, dlevel };
    let from = DLevel { dnum, dlevel: 1 };
    if dlevel == 0 {
        let branch = w.dungeon.branch_at(from).expect("a way out");
        dest = if branch.end1 == from {
            branch.end2
        } else {
            branch.end1
        };
    }
    w.level.set_tile(at, Tile::Stairs { up });
    w.stairway_add(at, up, false, dest);
}

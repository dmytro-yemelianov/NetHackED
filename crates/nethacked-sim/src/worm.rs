//! Long worms (C worm.c). X1 wrote the state; L1 fills the rest.

#![allow(clippy::ptr_arg)] // the stubs take `events` as the cards will use it

use crate::events::GameEvent;
use nethacked_arena::ActorId;
use nethacked_data::attack_tables::MAX_NUM_WORMS;
use nethacked_types::Coord;

use crate::world::SimulationWorld;
use serde::{Deserialize, Serialize};

/// C `wheads[]`, `wtails[]` and `wgrowtime[]` (worm.c:77): the tails of the
/// long worms of a level, by `wormno`. `segments[n]` is C's chain of worm
/// `n` from `wheads[n]` (the head's own square) to `wtails[n]` (the tail
/// end), empty for a number in no use. Saved with the level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Worms {
    /// The squares of each worm's segments, head first.
    pub segments: Vec<Vec<Coord>>,
    /// C `wgrowtime`: the turn each worm grows next (0 for none).
    pub growtime: Vec<i64>,
}

impl Default for Worms {
    fn default() -> Self {
        let n = MAX_NUM_WORMS as usize;
        Self {
            segments: vec![Vec::new(); n],
            growtime: vec![0; n],
        }
    }
}

impl Worms {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl SimulationWorld {
    /// C `wormhitu(worm)` (worm.c). Stub (L1): false.
    // C: worm.c wormhitu
    pub fn wormhitu(&mut self, _worm: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("wormhitu");
        false
    }

    /// C `cutworm(worm, at, cuttier)` (worm.c). Stub (L1): nothing.
    // C: worm.c cutworm
    pub fn cutworm(
        &mut self,
        _worm: ActorId,
        _at: Coord,
        _cuttier: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("cutworm");
    }

    /// C `worm_move(worm)` (worm.c). Stub (L1): nothing.
    // C: worm.c worm_move
    pub fn worm_move(&mut self, _worm: ActorId) {
        self.entered_stub("worm_move");
    }

    /// C `worm_nomove(worm)` (worm.c). Stub (L1): nothing.
    // C: worm.c worm_nomove
    pub fn worm_nomove(&mut self, _worm: ActorId) {
        self.entered_stub("worm_nomove");
    }

    /// C `wormgone(worm)` (worm.c). Stub (L1): nothing.
    // C: worm.c wormgone
    pub fn wormgone(&mut self, _worm: ActorId) {
        self.entered_stub("wormgone");
    }

    /// C `remove_worm(worm)` (worm.c). Stub (L1): nothing.
    // C: worm.c remove_worm
    pub fn remove_worm(&mut self, _worm: ActorId) {
        self.entered_stub("remove_worm");
    }

    /// C `redraw_worm(worm)` (worm.c). Stub (L1): nothing.
    // C: worm.c redraw_worm
    pub fn redraw_worm(&mut self, _worm: ActorId) {
        self.entered_stub("redraw_worm");
    }

    /// C `see_wsegs(worm)` (worm.c). Stub (L1): nothing.
    // C: worm.c see_wsegs
    pub fn see_wsegs(&mut self, _worm: ActorId) {
        self.entered_stub("see_wsegs");
    }

    /// C `place_worm_tail_randomly(worm, at)` (worm.c). Stub (L1): nothing.
    // C: worm.c place_worm_tail_randomly
    pub fn place_worm_tail_randomly(&mut self, _worm: ActorId, _at: Coord) {
        self.entered_stub("place_worm_tail_randomly");
    }

    /// C `worm_known(worm)` (worm.c). Stub (L1): false.
    // C: worm.c worm_known
    pub fn worm_known(&mut self, _worm: ActorId) -> bool {
        self.entered_stub("worm_known");
        false
    }

    /// C `worm_cross(x1, y1, x2, y2)` (worm.c). Stub (L1): false.
    // C: worm.c worm_cross
    pub fn worm_cross(&mut self, _x1: i32, _y1: i32, _x2: i32, _y2: i32) -> bool {
        self.entered_stub("worm_cross");
        false
    }

    /// C `count_wsegs(worm)` (worm.c). Stub (L1): 0.
    // C: worm.c count_wsegs
    pub fn count_wsegs(&mut self, _worm: ActorId) -> i32 {
        self.entered_stub("count_wsegs");
        0
    }
}

/// C `is_blade(obj) || is_axe(obj)` (objclass.h): a weapon of the dagger to
/// the saber skills, or an axe, cuts a long worm in two.
// C: uhitm.c hitum
pub(crate) fn slice_or_chop(w: &crate::weapon::WeaponObj) -> bool {
    use nethacked_types::{ItemClass, Skill};
    let Some((skill, _)) = w.skill else {
        return false;
    };
    let blade = w.class == ItemClass::Weapon
        && (Skill::Dagger as u8..=Skill::Saber as u8).contains(&(skill as u8));
    blade || skill == Skill::Axe
}

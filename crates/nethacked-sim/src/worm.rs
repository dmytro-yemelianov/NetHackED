//! Long worms (C worm.c). `Worms` is C's table of tails; the functions are
//! in `worm/`: the segments (`segs.rs`), the moves (`move.rs`), the cut
//! (`cut.rs`) and what is seen of a worm (`look.rs`).
//!
//! The engine has no `level.monsters[][]`: a worm is found on a square of its
//! tail through its table (`SimulationWorld::worm_tail_at`), so C's
//! `place_worm_seg` and the `remove_monster` of a segment are the table.
//!
//! Not modelled: the hero who hides under a worm's tail moves the worm
//! (mhitu.c:586, M7); `worm_move` in `muse.c:1059, 1155, 2540, 3132` is the
//! U lanes'; `count_wsegs > 5` in `dig.c:803` and `trap.c:1975, 2038, 2231`
//! (M6); the flips called in `sp_lev.c:663-665` and `remove_worm` called in
//! `mkmaze.c:1614` (M6); `mount_steed`'s long-worm tail (steed.c:260-268,
//! riding, M7); `mstatusline`'s `wseg_at` (insight.c:3294-3303, M8);
//! `detect_wsegs` (worm.c:503-519, the glyphs of monster detection, M7);
//! `size_wseg` (worm.c:827-830, wizard-mode statistics, M8);
//! `sanity_check_worm` and `wormno_sanity_check` (worm.c:639-703, M8, sanity
//! checks). `save_worm` and `rest_worm` (worm.c:528-603) are serde: the
//! table is a field of the world and goes with the level (`stored_worms`).

mod cut;
mod look;
mod r#move;
pub(crate) mod segs;

use nethacked_data::attack_tables::MAX_NUM_WORMS;
use nethacked_types::Coord;

use serde::{Deserialize, Serialize};

/// C `wheads[]`, `wtails[]` and `wgrowtime[]` (worm.c:77): the tails of the
/// long worms of a level, by `wormno`. `segments[n]` is C's chain of worm
/// `n` from `wheads[n]` (the head's own square) to `wtails[n]` (the tail
/// end), empty for a number in no use; slot 0 is never used (`get_wormno`
/// starts at 1). A segment at column 0 is off the map (C `wx == 0`). Saved
/// with the level.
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

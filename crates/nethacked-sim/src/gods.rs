//! The hero's standing with the gods: C `struct you`'s fields and the
//! globals of a prayer, with C's names.

use nethacked_types::Alignment;
use serde::{Deserialize, Serialize};

use crate::world::SimulationWorld;

/// C `u.ualignbase[]`'s indexes.
// C: you.h:457
pub const A_CURRENT: usize = 0;
pub const A_ORIGINAL: usize = 1;

/// What the gods hold about the hero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeroGods {
    /// C `u.ugangr`: how angry the gods are.
    // C: you.h:482
    pub ugangr: i32,
    /// C `u.ugifts`: artifacts bestowed.
    // C: you.h:483
    pub ugifts: i32,
    /// C `u.ublesscnt`: turns before a prayer is safe.
    // C: you.h:484
    pub ublesscnt: i32,
    /// C `u.uinvulnerable`: nothing touches her while she prays.
    // C: you.h:435
    pub uinvulnerable: bool,
    /// C `u.ualign.abuse`: the sum of the alignment she has lost.
    // C: align.h:13
    pub ualign_abuse: u32,
    /// C `u.ualignbase[CONVERT]`: the current and the original alignment.
    // C: you.h:459
    pub ualignbase: [Alignment; 2],
    /// C `u.moreluck`: the luck bonus of a carried luck stone.
    // C: you.h:460
    pub moreluck: i32,
    /// C `gp.p_trouble`: the trouble a prayer was heard in.
    // C: decl.h:795
    pub p_trouble: i32,
    /// C `gp.p_type`: (-1) really naughty to 3 really good.
    // C: decl.h:796
    pub p_type: i32,
    /// C `gp.p_aligntyp`: the god prayed to.
    // C: decl.h:794
    pub p_aligntyp: Alignment,
}

impl Default for HeroGods {
    /// C `u_init_misc`: no prayers just yet.
    // C: u_init.c:1005
    fn default() -> Self {
        Self {
            ugangr: 0,
            ugifts: 0,
            ublesscnt: 300,
            uinvulnerable: false,
            ualign_abuse: 0,
            ualignbase: [Alignment::Neutral; 2],
            moreluck: 0,
            p_trouble: 0,
            p_type: 0,
            p_aligntyp: Alignment::Neutral,
        }
    }
}

impl HeroGods {
    /// The gods of a new hero of alignment `align`.
    // C: u_init.c:1005 u_init_misc
    pub(crate) fn aligned(align: Alignment) -> Self {
        Self {
            ualignbase: [align; 2],
            ..Self::default()
        }
    }
}

impl SimulationWorld {
    /// C `Luck`: `u.uluck` and `u.moreluck`.
    // C: you.h:464
    pub(crate) fn luck(&self) -> i32 {
        self.player_luck + self.gods.moreluck
    }
}

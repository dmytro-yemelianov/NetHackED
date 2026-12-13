//! What C's `struct you` says of how far the hero sees and what holds her.

use nethacked_arena::ActorId;
use serde::{Deserialize, Serialize};

/// C `enum utraptypes` (you.h:345): what kind of trap holds the hero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UTrapType {
    #[default]
    None,
    BearTrap,
    Pit,
    Web,
    Lava,
    InFloor,
    BuriedBall,
}

/// C `struct you`'s words for the view and for who holds the hero. In play
/// they keep their first values: traps come with M6, being engulfed and held
/// with M5b, the Eyes of the Overworld with M7.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeroPlight {
    /// C `u.utrap`: the turns the trap still holds her.
    pub utrap: u32,
    /// C `u.utraptype`.
    pub utraptype: UTrapType,
    /// C `u.nv_range`: how far she sees in the dark; nothing in C changes it.
    pub nv_range: i32,
    /// C `u.xray_range`: how far she sees through walls; -1 for not at all.
    pub xray_range: i32,
    /// C `u.uswallow`: [`HeroPlight::ustuck`] has engulfed her.
    pub uswallow: bool,
    /// C `u.ustuck`: who engulfed her, holds her or is held by her.
    pub ustuck: Option<ActorId>,
    /// C `u.uundetected`: she hides, in the form of a hider (M7).
    pub uundetected: bool,
}

/// A new hero (C u_init.c:1019).
impl Default for HeroPlight {
    fn default() -> Self {
        Self {
            utrap: 0,
            utraptype: UTrapType::None,
            nv_range: 1,
            xray_range: -1,
            uswallow: false,
            ustuck: None,
            uundetected: false,
        }
    }
}

impl HeroPlight {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// C `u.utrap && u.utraptype == TT_PIT`.
    pub(crate) fn in_pit(&self) -> bool {
        self.utrap > 0 && self.utraptype == UTrapType::Pit
    }
}

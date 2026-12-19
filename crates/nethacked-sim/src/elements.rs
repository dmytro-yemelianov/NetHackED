//! Fire, cold, shock, acid and rust on armor and pack (C trap.c, zap.c, uhitm.c), M5b D1:
//! `erode_obj` and `erode_armor` in [`erode`], `destroy_items` in [`destroy`], what the
//! handlers of the elements share in [`effects`].

use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_i18n::Erosion;

mod destroy;
mod effects;
mod erode;
mod hits;

pub(crate) use hits::{element, on_fire};

/// C `EF_GREASE` (obj.h:463): grease protects the object.
pub const EF_GREASE: u32 = 0x1;
/// C `EF_DESTROY` (obj.h:464): an object eroded to the end is destroyed.
pub const EF_DESTROY: u32 = 0x2;
/// C `EF_VERBOSE` (obj.h:465): say more.
pub const EF_VERBOSE: u32 = 0x4;
// not modelled: EF_PAY 0x8, the bill of a shop's object (M5c)
/// C `MAX_ERODE` (obj.h:129).
pub const MAX_ERODE: u8 = 3;

/// C `ERODE_*` (hack.h): how an object is eroded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErodeType {
    /// `ERODE_BURN`.
    Burn,
    /// `ERODE_RUST`.
    Rust,
    /// `ERODE_ROT`.
    Rot,
    /// `ERODE_CORRODE`.
    Corrode,
}
// not modelled: ERODE_CRACK, the crystal plate mail of a hurtle (M6)

impl ErodeType {
    /// The words of `erode_obj`'s lines.
    pub(crate) fn words(self) -> Erosion {
        match self {
            ErodeType::Burn => Erosion::Burn,
            ErodeType::Rust => Erosion::Rust,
            ErodeType::Rot => Erosion::Rot,
            ErodeType::Corrode => Erosion::Corrode,
        }
    }
}

/// C `ER_NOTHING`, `ER_GREASED`, `ER_DAMAGED`, `ER_DESTROYED` (hack.h): what `erode_obj` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErodeResult {
    /// `ER_NOTHING`.
    Nothing,
    /// `ER_GREASED`.
    Greased,
    /// `ER_DAMAGED`.
    Damaged,
    /// `ER_DESTROYED`.
    Destroyed,
}

impl SimulationWorld {
    /// C `burnarmor(victim)` (trap.c). Stub (D1): false. Its lines come from `erode_obj`,
    /// which needs `events`, and X1's signature has none: reported, left to the orchestrator.
    // C: trap.c burnarmor
    pub fn burnarmor(&mut self, _victim: ActorId) -> bool {
        self.entered_stub("burnarmor");
        false
    }
}

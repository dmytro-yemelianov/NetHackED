//! Fire, cold, shock, acid and rust on armor and pack (C trap.c, zap.c, uhitm.c). X1 wrote the seams; D1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_arena::ItemId;
use nethacked_types::DamageType;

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
    /// C `burnarmor(victim)` (trap.c). Stub (D1): false.
    // C: trap.c burnarmor
    pub fn burnarmor(&mut self, _victim: ActorId) -> bool {
        self.entered_stub("burnarmor");
        false
    }

    /// C `erode_obj(item, ostr, kind, flags)` (trap.c). Stub (D1): nothing eroded.
    // C: trap.c erode_obj
    pub fn erode_obj(
        &mut self,
        _item: ItemId,
        _ostr: Option<&str>,
        _kind: ErodeType,
        _flags: u32,
        _events: &mut Vec<GameEvent>,
    ) -> ErodeResult {
        self.entered_stub("erode_obj");
        ErodeResult::Nothing
    }

    /// C `erode_armor(mdef, hurt)` (uhitm.c). Stub (D1): nothing.
    // C: uhitm.c erode_armor
    pub fn erode_armor(&mut self, _mdef: ActorId, _hurt: ErodeType, _events: &mut Vec<GameEvent>) {
        self.entered_stub("erode_armor");
    }

    /// C `destroy_items(victim, dmgtyp, dmg)` (zap.c). Stub (D1): 0.
    // C: zap.c destroy_items
    pub fn destroy_items(
        &mut self,
        _victim: ActorId,
        _dmgtyp: DamageType,
        _dmg: i32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("destroy_items");
        0
    }

    /// C `inventory_resistance_check(dmgtyp)` (zap.c). Stub (D1): 0.
    // C: zap.c inventory_resistance_check
    pub fn inventory_resistance_check(&mut self, _dmgtyp: DamageType) -> i32 {
        self.entered_stub("inventory_resistance_check");
        0
    }
}

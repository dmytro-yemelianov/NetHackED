//! The traps: C's `struct trap` and its types (trap.h).

use serde::{Deserialize, Serialize};

use crate::Coord;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrapType {
    Arrow,
    Dart,
    RockFall,
    Pit,
    SpikedPit,
    Teleport,
    Fire,
    LevelTeleport,
    Polymorph,
    AntiMagic,
    SleepingGas,
    Rust,
    Web,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrapState {
    Hidden,
    Revealed,
    Disarmed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrapRecord {
    pub id: usize,
    pub trap_type: TrapType,
    pub state: TrapState,
    pub coord: Coord,
}

//! The traps: C's `struct trap` and its types (trap.h).

use serde::{Deserialize, Serialize};

use crate::Coord;

/// C `enum trap_types`, each with its C number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrapType {
    Arrow = 1,
    Dart = 2,
    RockFall = 3,
    SqueakyBoard = 4,
    BearTrap = 5,
    Landmine = 6,
    RollingBoulder = 7,
    SleepingGas = 8,
    Rust = 9,
    Fire = 10,
    Pit = 11,
    SpikedPit = 12,
    Hole = 13,
    TrapDoor = 14,
    Teleport = 15,
    LevelTeleport = 16,
    MagicPortal = 17,
    Web = 18,
    Statue = 19,
    Magic = 20,
    AntiMagic = 21,
    Polymorph = 22,
    VibratingSquare = 23,
}

impl TrapType {
    /// Every type, in C's order.
    pub const ALL: [TrapType; 23] = {
        use TrapType::*;
        [
            Arrow,
            Dart,
            RockFall,
            SqueakyBoard,
            BearTrap,
            Landmine,
            RollingBoulder,
            SleepingGas,
            Rust,
            Fire,
            Pit,
            SpikedPit,
            Hole,
            TrapDoor,
            Teleport,
            LevelTeleport,
            MagicPortal,
            Web,
            Statue,
            Magic,
            AntiMagic,
            Polymorph,
            VibratingSquare,
        ]
    };

    /// C's `ttyp` number.
    pub const fn ttyp(self) -> i32 {
        self as i32
    }

    pub fn from_ttyp(ttyp: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.ttyp() == ttyp)
    }

    /// C `floor_trigger(ttyp)`: a trap that only what touches the floor
    /// sets off.
    // C: trap.c floor_trigger
    pub const fn floor_trigger(self) -> bool {
        use TrapType::*;
        matches!(
            self,
            Arrow
                | Dart
                | RockFall
                | SqueakyBoard
                | BearTrap
                | Landmine
                | RollingBoulder
                | SleepingGas
                | Rust
                | Fire
                | Pit
                | SpikedPit
                | Hole
                | TrapDoor
        )
    }
}

/// C's `union vl` of a trap, which the trap's type reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrapVl {
    #[default]
    None,
    /// C `launch_otyp`: what a rolling boulder trap rolls.
    LaunchOtyp(i16),
    /// C `launch2`: a rolling boulder trap's second end.
    Launch2(Coord),
    /// C `conjoined`: the sides on which a pit joins its neighbours.
    Conjoined(u8),
    /// C `tnote`: a squeaky board's note.
    Tnote(u8),
}

/// C `struct trap`; its square is `tx`, `ty`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrapRecord {
    pub trap_type: TrapType,
    pub coord: Coord,
    pub tseen: bool,
    pub once: bool,
    pub madeby_u: bool,
    /// C `dst`: the level a hole, trapdoor or portal leads to, as
    /// (`dnum`, `dlevel`).
    pub dst: Option<(i16, i16)>,
    /// C `launch`: where a rolling boulder starts.
    pub launch: Option<Coord>,
    pub vl: TrapVl,
}

impl TrapRecord {
    /// A trap as C `maketrap` leaves one: unseen (a hole is always seen),
    /// with nothing to launch and nowhere to lead.
    // C: trap.c maketrap
    pub fn new(trap_type: TrapType, coord: Coord) -> Self {
        TrapRecord {
            trap_type,
            coord,
            tseen: trap_type == TrapType::Hole,
            once: false,
            madeby_u: false,
            dst: None,
            launch: None,
            vl: TrapVl::None,
        }
    }
}

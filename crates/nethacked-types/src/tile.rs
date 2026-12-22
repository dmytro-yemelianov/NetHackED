//! A square's terrain: C's `levl[x][y].typ` with the flags of rm.h.

use serde::{Deserialize, Serialize};

use crate::{Alignment, BranchId};

/// Door states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DoorState {
    Open,
    Closed,
    Locked,
    Broken,
    /// Empty doorway, C `D_NODOOR` (rm.h:233). Doorless like `Broken`
    /// (hack.c:4063 `doorless_door`). Appended last for save compatibility.
    NoDoor,
}

/// Map tile representation eliminating C NetHack rm.flags bitfield collisions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tile {
    Stone,
    Wall {
        horizontal: bool,
    },
    Corr,
    Room,
    Door {
        state: DoorState,
        trapped: bool,
    },
    SecretDoor {
        locked: bool,
    },
    Stairs {
        up: bool,
    },
    BranchStairs {
        branch: BranchId,
        level: usize,
        up: bool,
    },
    Pit {
        filled: bool,
    },
    Altar {
        align: Alignment,
    },
    HighAltar {
        align: Alignment,
    },
    Drawbridge {
        open: bool,
    },
    Moat,
    Pool {
        frozen: bool,
    },
    Lava,
}

impl Tile {
    pub fn is_passable(&self) -> bool {
        match self {
            Tile::Corr
            | Tile::Room
            | Tile::Stairs { .. }
            | Tile::BranchStairs { .. }
            | Tile::Altar { .. }
            | Tile::HighAltar { .. } => true,
            Tile::Drawbridge { open } => *open,
            Tile::Pit { filled } => *filled,
            Tile::Door { state, .. } => matches!(
                state,
                DoorState::Open | DoorState::Broken | DoorState::NoDoor
            ),
            Tile::Pool { frozen } => *frozen,
            _ => false,
        }
    }

    pub fn is_transparent(&self) -> bool {
        match self {
            Tile::Room
            | Tile::Corr
            | Tile::Stairs { .. }
            | Tile::BranchStairs { .. }
            | Tile::Pit { .. }
            | Tile::Altar { .. }
            | Tile::HighAltar { .. }
            | Tile::Pool { .. }
            | Tile::Lava
            | Tile::Moat => true,
            Tile::Drawbridge { open } => *open,
            Tile::Door { state, .. } => matches!(
                state,
                DoorState::Open | DoorState::Broken | DoorState::NoDoor
            ),
            _ => false,
        }
    }

    /// True for a door that still has its door: open, closed or locked.
    /// The complement of C `doorless_door` (hack.c:4063-4073) among door
    /// tiles; a secret door is not a door yet (`SDOOR` is not `IS_DOOR`,
    /// rm.h:121).
    pub fn has_intact_door(&self) -> bool {
        matches!(
            self,
            Tile::Door {
                state: DoorState::Open | DoorState::Closed | DoorState::Locked,
                ..
            }
        )
    }

    pub fn open_door(&mut self) {
        if let Tile::Door { state, .. } = self {
            if *state == DoorState::Closed {
                *state = DoorState::Open;
            }
        }
    }

    pub fn close_door(&mut self) {
        if let Tile::Door { state, .. } = self {
            if *state == DoorState::Open {
                *state = DoorState::Closed;
            }
        }
    }

    pub fn unlock_door(&mut self) {
        if let Tile::Door { state, .. } = self {
            if *state == DoorState::Locked {
                *state = DoorState::Closed;
            }
        }
    }

    pub fn break_door(&mut self) {
        if let Tile::Door { state, trapped } = self {
            *state = DoorState::Broken;
            *trapped = false;
        }
    }

    pub fn reveal_secret_door(&mut self) {
        if let Tile::SecretDoor { locked } = self {
            let state = if *locked {
                DoorState::Locked
            } else {
                DoorState::Closed
            };
            *self = Tile::Door {
                state,
                trapped: false,
            };
        }
    }
}

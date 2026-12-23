//! A square's terrain: C's `levl[x][y].typ` with the flags of rm.h.

use serde::{Deserialize, Serialize};

use crate::{Alignment, BranchId, DbDir, DbUnder, WallType};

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
    /// C `VWALL` to `TRWALL`.
    Wall {
        typ: WallType,
    },
    Corr,
    Room,
    Door {
        state: DoorState,
        trapped: bool,
    },
    SecretDoor {
        locked: bool,
        trapped: bool,
    },
    Stairs {
        up: bool,
    },
    BranchStairs {
        branch: BranchId,
        level: usize,
        up: bool,
    },
    /// C `altarmask`: the god's alignment, `AM_SHRINE` and `AM_SANCTUM`.
    Altar {
        align: Alignment,
        shrine: bool,
        sanctum: bool,
    },
    /// C `DRAWBRIDGE_UP`, or `DRAWBRIDGE_DOWN` when `open`.
    Drawbridge {
        open: bool,
        dir: DbDir,
        under: DbUnder,
    },
    /// C `DBWALL`: the raised span in its portcullis.
    DrawbridgeWall,
    Moat,
    Pool,
    Lava,
    /// C `SCORR`: a corridor not yet found.
    SecretCorr,
    /// C `WATER`: a wall of water.
    Water,
    LavaWall,
    IronBars,
    Ladder {
        up: bool,
    },
    /// C `F_LOOTED`, `F_WARNED`, `blessedftn`.
    Fountain {
        looted: bool,
        warned: bool,
        blessed: bool,
    },
    /// C `T_LOOTED`.
    Throne {
        looted: bool,
    },
    /// C `S_LPUDDING`, `S_LDWASHER`, `S_LRING`.
    Sink {
        pudding: bool,
        dishwasher: bool,
        ring: bool,
    },
    /// C `TREE_LOOTED`, `TREE_SWARM`.
    Tree {
        looted: bool,
        swarm: bool,
    },
    /// C `disturbed`, `emptygrave`.
    Grave {
        disturbed: bool,
        empty: bool,
    },
    /// C `ICE`; `was_moat` is `ICED_MOAT`, else `ICED_POOL`.
    Ice {
        was_moat: bool,
    },
    Air,
    Cloud,
}

impl Tile {
    /// C `levl[x][y].typ` of this tile (rm.h `enum levl_typ_types`).
    pub fn typ(&self) -> u8 {
        match self {
            Tile::Stone => 0,
            Tile::Wall { typ } => *typ as u8,
            Tile::Tree { .. } => 13,
            Tile::SecretDoor { .. } => 14,
            Tile::SecretCorr => 15,
            Tile::Pool => 16,
            Tile::Moat => 17,
            Tile::Water => 18,
            Tile::DrawbridgeWall => 12,
            Tile::Drawbridge { open: false, .. } => 19,
            Tile::Lava => 20,
            Tile::LavaWall => 21,
            Tile::IronBars => 22,
            Tile::Door { .. } => 23,
            Tile::Corr => 24,
            Tile::Room => 25,
            Tile::Stairs { .. } | Tile::BranchStairs { .. } => 26,
            Tile::Ladder { .. } => 27,
            Tile::Fountain { .. } => 28,
            Tile::Throne { .. } => 29,
            Tile::Sink { .. } => 30,
            Tile::Grave { .. } => 31,
            Tile::Altar { .. } => 32,
            Tile::Ice { .. } => 33,
            Tile::Drawbridge { open: true, .. } => 34,
            Tile::Air => 35,
            Tile::Cloud => 36,
        }
    }

    /// C `IS_WALL(typ)`.
    pub fn is_wall(&self) -> bool {
        (1..=12).contains(&self.typ())
    }

    /// C `IS_STWALL(typ)`: stone or a wall.
    pub fn is_stwall(&self) -> bool {
        self.typ() <= 12
    }

    /// C `IS_OBSTRUCTED(typ)`: absolutely nonaccessible.
    pub fn is_obstructed(&self) -> bool {
        self.typ() < 16
    }

    /// C `ZAP_POS(typ)`.
    pub fn zap_pos(&self) -> bool {
        self.typ() >= 16
    }

    /// C `ACCESSIBLE(typ)`: a good position, closed doors among them.
    pub fn accessible(&self) -> bool {
        self.typ() >= 23
    }

    /// C `IS_ROOM(typ)`: rooms, stairs, furniture and what follows them.
    pub fn is_room(&self) -> bool {
        self.typ() >= 25
    }

    /// C `IS_FURNITURE(typ)`.
    pub fn is_furniture(&self) -> bool {
        (26..=32).contains(&self.typ())
    }

    /// C `IS_AIR(typ)`.
    pub fn is_air(&self) -> bool {
        matches!(self, Tile::Air | Tile::Cloud)
    }

    /// C `closed_door(x, y)`: a closed or locked door.
    pub fn is_closed_door(&self) -> bool {
        matches!(
            self,
            Tile::Door {
                state: DoorState::Closed | DoorState::Locked,
                ..
            }
        )
    }

    /// Where the hero or a walking monster may stand: C `ACCESSIBLE` and not
    /// a closed door.
    pub fn is_passable(&self) -> bool {
        self.accessible() && !self.is_closed_door()
    }

    /// C `does_block` of the terrain alone (vision.c): rock, walls, trees,
    /// closed doors, clouds and the walls of water and lava block sight. A
    /// raised drawbridge blocks too: the engine's castle has one with no gate
    /// wall (`DBWALL`), and it stands for it.
    pub fn is_transparent(&self) -> bool {
        !(self.is_obstructed()
            || self.is_closed_door()
            || matches!(
                self,
                Tile::Cloud | Tile::Water | Tile::LavaWall | Tile::Drawbridge { open: false, .. }
            ))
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

    /// C `cvt_sdoor_to_door` (detect.c) off the Rogue level: closed or locked,
    /// and it might be trapped.
    pub fn reveal_secret_door(&mut self) {
        if let Tile::SecretDoor { locked, trapped } = *self {
            let state = if locked {
                DoorState::Locked
            } else {
                DoorState::Closed
            };
            *self = Tile::Door { state, trapped };
        }
    }
}

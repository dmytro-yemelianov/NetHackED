//! `des.door`: a door at a square, or by chance in a wall of the room.

use nethacked_lua::{Error, Lua, Value};
use nethacked_types::{Coord, DoorState, Tile};
use nethacked_types::{D_BROKEN, D_CLOSED, D_ISOPEN, D_LOCKED, D_NODOOR, D_SECRET, D_TRAPPED};

use crate::monmove::isok;
use crate::splev::lua::args::*;
use crate::splev::lua::coord::{get_table_xy_or_coord, sp_coord_pack};
use crate::splev::lua::location::ANY_LOC;
use crate::world::SimulationWorld;

// sp_lev.h:9-14
pub(super) const W_RANDOM: i32 = -1;
pub(super) const W_NORTH: i32 = 1;
pub(super) const W_SOUTH: i32 = 2;
pub(super) const W_EAST: i32 = 4;
pub(super) const W_WEST: i32 = 8;
pub(super) const W_ANY: i32 = W_NORTH | W_SOUTH | W_EAST | W_WEST;

/// The level files' names of the walls.
// C: sp_lev.c lspo_door, lspo_corridor
pub(super) const WALLDIRS: [&str; 6] = ["all", "random", "north", "west", "east", "south"];

/// C `room_door` (sp_lev.h): a door somewhere in a wall of a room; `-1`, or no `mask`, is a value by chance.
struct RoomDoor {
    secret: i32,
    /// C's `doormask`.
    mask: Option<u8>,
    pos: i32,
    wall: i32,
}

impl SimulationWorld {
    /// C `rnddoor()`: the state of a door.
    // C: sp_lev.c rnddoor
    fn rnddoor(&mut self) -> u8 {
        const STATE: [u8; 5] = [D_NODOOR, D_BROKEN, D_ISOPEN, D_CLOSED, D_LOCKED];
        STATE[self.rn2(STATE.len() as u32) as usize]
    }

    /// C `levl[x][y].doormask = mask` of a door or, with `secret`, a secret door; `doormask`
    /// has 5 bits, so `D_SECRET` is lost.
    // C: rm.h doormask
    fn set_doormask(&mut self, at: Coord, secret: bool, mask: u8) {
        let trapped = mask & D_TRAPPED != 0;
        let tile = if secret {
            let locked = mask & D_LOCKED != 0;
            Tile::SecretDoor { locked, trapped }
        } else {
            let state = match mask & 0xf {
                D_BROKEN => DoorState::Broken,
                D_ISOPEN => DoorState::Open,
                D_CLOSED => DoorState::Closed,
                D_LOCKED => DoorState::Locked,
                _ => DoorState::NoDoor,
            };
            Tile::Door { state, trapped }
        };
        self.level.set_tile(at, tile);
        self.set_rm_flags(at, mask & 0x1f);
    }

    /// `create_door`'s state of a door by chance: locked, closed, or a doorway?
    // C: sp_lev.c create_door
    fn random_doormask(&mut self, secret: bool) -> u8 {
        if secret {
            let mask = match self.rn2(5) {
                0 => D_LOCKED,
                _ => D_CLOSED,
            };
            let trapped = self.rn2(20) == 0;
            return if trapped { mask | D_TRAPPED } else { mask };
        }
        if self.rn2(3) != 0 {
            return D_NODOOR;
        }
        let mask = if self.rn2(5) == 0 {
            D_ISOPEN
        } else if self.rn2(6) == 0 {
            D_LOCKED
        } else {
            D_CLOSED
        };
        if mask != D_ISOPEN && self.rn2(25) == 0 {
            return mask | D_TRAPPED;
        }
        mask
    }

    /// `create_door`'s try: a place in a wall by chance, when `dd` allows that wall, a door
    /// can be there and what is outside of it is open.
    // C: sp_lev.c create_door
    fn door_place(&mut self, dd: &RoomDoor, broom: usize) -> Option<Coord> {
        let r = self.interior(broom);
        let (wall, dx, dy) = [
            (W_NORTH, 0, -1),
            (W_SOUTH, 0, 1),
            (W_WEST, -1, 0),
            (W_EAST, 1, 0),
        ][self.rn2(4) as usize];
        if dd.wall & wall == 0 {
            return None;
        }
        let along = if dx == 0 { r.hx - r.lx } else { r.hy - r.ly };
        let pos = match dd.pos {
            -1 => self.rn2((1 + along) as u32) as i32,
            pos => pos,
        };
        let (x, y) = match wall {
            W_NORTH => (r.lx + pos, r.ly - 1),
            W_SOUTH => (r.lx + pos, r.hy + 1),
            W_WEST => (r.lx - 1, r.ly + pos),
            _ => (r.hx + 1, r.ly + pos),
        };
        let beyond = isok(x + dx, y + dy)?;
        if self.level.get_tile(beyond).is_obstructed() || !self.okdoor(x, y) {
            return None;
        }
        isok(x, y)
    }

    /// C `create_door(dd, broom)`: a door in a wall of the room.
    // C: sp_lev.c create_door
    fn create_door(&mut self, mut dd: RoomDoor, broom: usize) {
        if dd.secret == -1 {
            dd.secret = self.rn2(2) as i32;
        }
        if dd.wall == W_RANDOM {
            dd.wall = W_ANY;
        }
        let secret = dd.secret != 0;
        let mask = match dd.mask {
            Some(mask) => mask,
            None => self.random_doormask(secret),
        };
        // not modelled: impossible("create_door: Can't find a proper place!") (interface, M8)
        let Some(at) = (0..100).find_map(|_| self.door_place(&dd, broom)) else {
            return;
        };
        if self.level.get_tile(at).can_overwrite_terrain() {
            self.set_doormask(at, secret, mask);
        }
    }

    /// C `sel_set_door(x, y, &typ)`: a door of the state `typ` at `at`; one already there
    /// stays secret or not, as it is.
    // C: sp_lev.c sel_set_door
    fn sel_set_door(&mut self, at: Coord, mut typ: u8) {
        let secret = match self.level.get_tile(at) {
            Tile::Door { .. } => false,
            Tile::SecretDoor { .. } => true,
            _ => {
                let secret = typ & D_SECRET != 0;
                self.set_doormask(at, secret, D_NODOOR);
                secret
            }
        };
        if typ & D_SECRET != 0 {
            typ = (typ & !D_SECRET).max(D_CLOSED);
        }
        self.set_door_orientation(at.x as i32, at.y as i32);
        self.set_doormask(at, secret, typ);
        self.making_mut().splev_map[at.x][at.y] = true;
    }
}

/// C `lspo_door(L)`: `des.door({ x =, y =, state = })`, `des.door({ wall =, pos =, state = })`
/// or `des.door(state, x, y)`.
// C: sp_lev.c lspo_door
pub fn lspo_door(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    const DOORSTATES: [&str; 7] = [
        "random", "open", "closed", "locked", "nodoor", "broken", "secret",
    ];
    const DOORSTATES2I: [Option<u8>; 7] = [
        None,
        Some(D_ISOPEN),
        Some(D_CLOSED),
        Some(D_LOCKED),
        Some(D_NODOOR),
        Some(D_BROKEN),
        Some(D_SECRET),
    ];
    // "random" is also W_ANY: create_door wants a mask of acceptable walls
    const WALLDIRS2I: [i32; 6] = [W_ANY, W_ANY, W_NORTH, W_WEST, W_EAST, W_SOUTH];
    world.create_des_coder();
    let (msk, x, y) = if let [state, x, y] = &args[..] {
        let msk = DOORSTATES2I[lua.check_option(Some(state), 1, Some("random"), &DOORSTATES)?];
        (msk, lua.check_int(Some(x), 2)?, lua.check_int(Some(y), 3)?)
    } else {
        lcheck_param_table(lua, &mut args)?;
        let (x, y) = get_table_xy_or_coord(lua, &args)?;
        let state = get_table_option(lua, &args, "state", Some("random"), &DOORSTATES)?;
        (DOORSTATES2I[state], x, y)
    };
    let typ = msk.unwrap_or_else(|| world.rnddoor());
    let croom = world.coder_croom();
    if (x, y) == (-1, -1) {
        // C's lua_getfield on the number of the other form
        lua.check_table(args.first(), Lua::<SimulationWorld>::FIELD)?;
        let wall = get_table_option(lua, &args, "wall", Some("all"), &WALLDIRS);
        let dd = RoomDoor {
            secret: i32::from(typ == D_SECRET),
            mask: msk,
            pos: get_table_int_opt(lua, &args, "pos", -1)?,
            wall: WALLDIRS2I[wall?],
        };
        // C has no room to read outside of one
        let croom = croom.ok_or_else(|| nhl_error(lua, "door outside of a room"))?;
        world.create_door(dd, croom);
        return Ok(Vec::new());
    }
    let (x, y) = world.get_location_coord(ANY_LOC, croom, sp_coord_pack(x, y));
    let Some(at) = isok(x, y) else {
        return Err(nhl_error(lua, "door coord not ok"));
    };
    world.sel_set_door(at, typ);
    Ok(Vec::new())
}

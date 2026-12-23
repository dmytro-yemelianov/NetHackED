//! `des.room`: a room, or a room in a room, with its contents.

use nethacked_dungeon::room::rtype::{OROOM, SHOPBASE};
use nethacked_dungeon::room::RoomType;
use nethacked_dungeon::room::MAXNROFROOMS;
use nethacked_lua::{Error, Lua, Value};
use nethacked_types::Tile;

use super::{get_table_roomtype_opt, l_push_mkroom_table};
use crate::mklev::RoomSpec;
use crate::monmove::isok;
use crate::splev::lua::args::*;
use crate::splev::lua::coord::get_table_xy_or_coord;
use crate::splev::lua::location::DRY;
use crate::splev::MAX_NESTED_ROOMS;
use crate::world::SimulationWorld;

// sp_lev.c:166-173
const SPLEV_LEFT: i32 = 1;
const SPLEV_H_LEFT: i32 = 2;
const SPLEV_CENTER: i32 = 3;
const SPLEV_H_RIGHT: i32 = 4;
const SPLEV_RIGHT: i32 = 5;
const TOP: i32 = 1;
const BOTTOM: i32 = 5;

/// C `room` (sp_lev.h): what `des.room` asks for.
struct AskedRoom {
    spec: RoomSpec,
    chance: i32,
    needfill: i8,
    joined: bool,
}

/// The room of the table that is the first argument.
// C: sp_lev.c lspo_room
fn asked_room(
    lua: &mut Lua<SimulationWorld>,
    themed: bool,
    args: &[Value],
) -> Result<AskedRoom, Error> {
    const LEFT_OR_RIGHT: [&str; 7] = [
        "left",
        "half-left",
        "center",
        "half-right",
        "right",
        "none",
        "random",
    ];
    const L_OR_R2I: [i32; 7] = [
        SPLEV_LEFT,
        SPLEV_H_LEFT,
        SPLEV_CENTER,
        SPLEV_H_RIGHT,
        SPLEV_RIGHT,
        -1,
        -1,
    ];
    const TOP_OR_BOT: [&str; 5] = ["top", "center", "bottom", "none", "random"];
    const T_OR_B2I: [i32; 5] = [TOP, SPLEV_CENTER, BOTTOM, -1, -1];
    let (x, y) = get_table_xy_or_coord(lua, args)?;
    if (x == -1 || y == -1) && x != y {
        return Err(nhl_error(lua, "Room must have both x and y"));
    }
    let w = get_table_int_opt(lua, args, "w", -1)?;
    let h = get_table_int_opt(lua, args, "h", -1)?;
    if (w == -1 || h == -1) && w != h {
        return Err(nhl_error(lua, "Room must have both w and h"));
    }
    let xal = get_table_option(lua, args, "xalign", Some("random"), &LEFT_OR_RIGHT)?;
    let yal = get_table_option(lua, args, "yalign", Some("random"), &TOP_OR_BOT)?;
    let rtype = get_table_roomtype_opt(lua, args, "type", OROOM.into())?;
    let chance = get_table_int_opt(lua, args, "chance", 100)?;
    let rlit = get_table_int_opt(lua, args, "lit", -1)?;
    // theme rooms default to unfilled
    let needfill = get_table_int_opt(lua, args, "filled", i32::from(!themed))?;
    let joined = get_table_boolean_opt(lua, args, "joined", 1)? != 0;
    Ok(AskedRoom {
        spec: RoomSpec {
            x: x as i32,
            y: y as i32,
            w,
            h,
            xal: L_OR_R2I[xal],
            yal: T_OR_B2I[yal],
            rtype: rtype as i8,
            rlit,
        },
        chance,
        needfill: needfill as i8,
        joined,
    })
}

impl SimulationWorld {
    /// C `get_room_loc(&x, &y, croom)`: `x, y` of the room, a coordinate below 0 being one by
    /// chance, as a square of the level; `None` is C's panic: no place in the room.
    // C: sp_lev.c get_room_loc
    pub fn get_room_loc(&mut self, (mut x, mut y): (i32, i32), croom: usize) -> Option<(i32, i32)> {
        if x < 0 && y < 0 {
            let room = self.svr_room(croom).copied()?;
            return self.somexy_at(&room, &mut x, &mut y).then_some((x, y));
        }
        let r = self.interior(croom);
        if x < 0 {
            x = self.rn2((r.hx - r.lx + 1) as u32) as i32;
        }
        if y < 0 {
            y = self.rn2((r.hy - r.ly + 1) as u32) as i32;
        }
        Some((x + r.lx, y + r.ly))
    }

    /// C `get_free_room_loc(&x, &y, croom, pos)`: the packed coordinate `pos` of the room, or
    /// when that is not bare floor another square of it that is. Every caller of C's has
    /// -1, -1 in `x, y`. `None` is C's panic: no floor found.
    // C: sp_lev.c get_free_room_loc
    pub fn get_free_room_loc(&mut self, croom: usize, pos: i64) -> Option<(i32, i32)> {
        let floor = |w: &Self, (x, y): (i32, i32)| {
            isok(x, y).is_some_and(|at| *w.level.get_tile(at) == Tile::Room)
        };
        let at = self.get_location_coord(DRY, Some(croom), pos);
        if floor(self, at) {
            return Some(at);
        }
        for _ in 0..=100 {
            let at = self.get_room_loc((-1, -1), croom)?;
            if floor(self, at) {
                return Some(at);
            }
        }
        None
    }

    /// C `create_subroom(proom, x, y, w, h, rtype, rlit)`: a room in room `proom`, `x, y` from
    /// its corner; `-1` is a value by chance. `false` when `proom` is too small.
    // C: sp_lev.c create_subroom
    pub(crate) fn create_subroom(&mut self, proom: usize, spec: RoomSpec) -> bool {
        let r = self.interior(proom);
        let (width, height) = (r.hx - r.lx + 1, r.hy - r.ly + 1);
        // There is a minimum size for the parent room
        if width < 4 || height < 4 {
            return false;
        }
        let mut or_rnd = |value: i32, x: i32| match value {
            -1 => self.rnd(x.max(0) as u32) as i32,
            _ => value,
        };
        let w = or_rnd(spec.w, width - 3);
        let h = or_rnd(spec.h, height - 3);
        let mut x = or_rnd(spec.x, width - w);
        let mut y = or_rnd(spec.y, height - h);
        if x == 1 {
            x = 0;
        }
        if y == 1 {
            y = 0;
        }
        x += i32::from(x + w + 1 == width);
        y += i32::from(y + h + 1 == height);
        let rtype = if spec.rtype == -1 { OROOM } else { spec.rtype };
        let lit = self.litstate_rnd(spec.rlit);
        let (lx, ly) = (r.lx + x, r.ly + y);
        self.add_subroom(proom, (lx, ly, lx + w - 1, ly + h - 1), lit, rtype, false);
        true
    }

    /// C `build_room(r, mkr)`: the room asked for, in room `mkr` if there is one; of its type
    /// by `chance`. Its index, `None` when there was no place for it.
    // C: sp_lev.c build_room
    fn build_room(&mut self, r: &AskedRoom, mkr: Option<usize>) -> Option<usize> {
        let typed = r.chance == 0 || (self.rn2(100) as i32) < r.chance;
        let spec = RoomSpec {
            rtype: if typed { r.spec.rtype } else { OROOM },
            ..r.spec
        };
        let (aroom, okroom) = match mkr {
            Some(mkr) => {
                let aroom = MAXNROFROOMS + 1 + self.level.subrooms.len();
                (aroom, self.create_subroom(mkr, spec))
            }
            None => (self.level.rooms.len(), self.create_room(spec)),
        };
        if !okroom {
            return None;
        }
        self.topologize(aroom); // set roomno
                                // `None` for a vault: C's room there is only half made, and no level file asks for one
        let room = self.svr_room_mut(aroom)?;
        room.needfill = r.needfill;
        room.needjoining = r.joined;
        if spec.rtype >= SHOPBASE {
            room.room_type = RoomType::Shop;
        }
        Some(aroom)
    }

    /// C `spo_endroom(coder)`: the file is done with the innermost room. C's `coder` is unused
    /// there and is `making`'s here.
    // C: sp_lev.c spo_endroom
    pub fn spo_endroom(&mut self) {
        let coder = self.coder_mut();
        if coder.n_subroom > 1 {
            coder.n_subroom -= 1;
            let n = coder.n_subroom as usize;
            coder.tmproomlist[n] = None;
            coder.failed_room[n] = true;
        } else if self.making_mut().xsize <= 1 && self.making_mut().ysize <= 1 {
            // no subroom, get out of top-level room: what comes outside of it, without a map,
            // needs a sensible place
            self.reset_xystart_size();
        }
        self.update_croom();
    }

    /// C `update_croom()`: the coder's room is the innermost one open.
    // C: sp_lev.c update_croom
    pub fn update_croom(&mut self) {
        let making = self.making.as_mut();
        let Some(coder) = making.and_then(|m| m.coder.as_mut()) else {
            return;
        };
        coder.croom = match coder.n_subroom {
            0 => None,
            n => coder.tmproomlist[n as usize - 1],
        };
    }

    /// `lspo_room`: the coder is in room `room`, or in one that could not be made.
    // C: sp_lev.c lspo_room
    fn open_room(&mut self, room: Option<usize>) {
        let coder = self.coder_mut();
        let n = coder.n_subroom as usize;
        coder.tmproomlist[n] = room;
        coder.failed_room[n] = room.is_none();
        let parent = coder.tmproomlist[n - 1].filter(|_| room.is_some());
        coder.n_subroom += 1;
        // added a subroom, make parent room irregular
        if let Some(parent) = parent.and_then(|p| self.svr_room_mut(p)) {
            parent.irregular = true;
        }
        self.update_croom();
    }
}

/// C `lspo_room(L)`: `des.room({ type =, lit =, x =, y =, xalign =, yalign =, w =, h =,
/// contents = function })`.
// C: sp_lev.c lspo_room
pub fn lspo_room(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    let themed = world.making_mut().in_mk_themerooms;
    if themed && world.making_mut().themeroom_failed {
        return Ok(Vec::new());
    }
    lcheck_param_table(lua, &mut args)?;
    let n = world.coder_mut().n_subroom as usize;
    if n > MAX_NESTED_ROOMS {
        return Err(Error::msg("Too deeply nested rooms?!")); // C's panic
    }
    let asked = asked_room(lua, themed, &args)?;
    // failed to create parent room, so fail this too
    if !world.coder_mut().failed_room[n - 1] {
        let croom = world.coder_croom();
        if let Some(room) = world.build_room(&asked, croom) {
            world.open_room(Some(room));
            let contents = field(lua, &args, "contents");
            if matches!(contents, Value::Function(_)) {
                let made = world.svr_room(room).copied();
                let table = l_push_mkroom_table(lua, &made.expect("just built"))?;
                lua.call(world, &contents, vec![table])?;
            }
            world.spo_endroom();
            world.add_doors_to_room(room);
            return Ok(Vec::new());
        }
    }
    world.open_room(None);
    world.spo_endroom();
    if themed {
        world.making_mut().themeroom_failed = true;
    }
    Ok(Vec::new())
}

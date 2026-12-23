//! `des.corridor` and `des.random_corridors`.

use nethacked_lua::{Error, Lua, Value};
use nethacked_types::Tile;

use super::door::{WALLDIRS, W_ANY, W_EAST, W_NORTH, W_RANDOM, W_SOUTH, W_WEST};
use crate::splev::lua::args::*;
use crate::world::SimulationWorld;

/// C `corridor`'s `src` and `dest` (sp_lev.h): door `door` in the wall `wall` of room `room`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CorridorEnd {
    pub room: i32,
    pub door: i32,
    pub wall: i32,
}

/// The step out of a room through its wall `wall`.
fn outward((x, y): (i32, i32), wall: i32) -> (i32, i32) {
    match wall {
        W_NORTH => (x, y - 1),
        W_SOUTH => (x, y + 1),
        W_WEST => (x - 1, y),
        W_EAST => (x + 1, y),
        _ => (x, y),
    }
}

impl SimulationWorld {
    /// C `search_door(croom, &x, &y, wall, cnt)`: door `cnt` (from 0) in the wall `wall` of
    /// the room. `None` as well where C would read a room that is not there.
    // C: sp_lev.c search_door
    fn search_door(&self, end: CorridorEnd) -> Option<(i32, i32)> {
        let croom = usize::try_from(end.room).ok()?;
        self.svr_room(croom)?;
        let r = self.interior(croom);
        let (dx, dy, mut xx, mut yy) = match end.wall {
            W_SOUTH => (1, 0, r.lx, r.hy + 1),
            W_NORTH => (1, 0, r.lx, r.ly - 1),
            W_EAST => (0, 1, r.hx + 1, r.ly),
            W_WEST => (0, 1, r.lx - 1, r.ly),
            _ => return None, // C's panic: "search_door: Bad wall!"
        };
        let mut cnt = end.door;
        while xx <= r.hx + 1 && yy <= r.hy + 1 {
            if self.is_door_xy(xx, yy) {
                if cnt <= 0 {
                    return Some((xx, yy));
                }
                cnt -= 1;
            }
            xx += dx;
            yy += dy;
        }
        None
    }

    /// C `create_corridor(c)`: a corridor between two doors; with no room to start from, those
    /// of an ordinary level.
    // C: sp_lev.c create_corridor
    fn create_corridor(&mut self, src: CorridorEnd, dest: CorridorEnd) {
        if src.room == -1 {
            self.with_events(|world, events| world.makecorridors(events));
            return;
        }
        // not modelled: impossible("create_corridor to/from a random wall") (interface, M8)
        if [src.wall, dest.wall]
            .iter()
            .any(|&w| w == W_ANY || w == W_RANDOM)
        {
            return;
        }
        let Some(org) = self.search_door(src) else {
            return;
        };
        if dest.room == -1 {
            return;
        }
        let Some(to) = self.search_door(dest) else {
            return;
        };
        let (org, to) = (outward(org, src.wall), outward(to, dest.wall));
        self.dig_corridor(org, to, false, &Tile::Corr, &Tile::Stone);
    }
}

/// C `lspo_corridor(L)`: `des.corridor({ srcroom =, srcdoor =, srcwall =, destroom =,
/// destdoor =, destwall = })`.
// C: sp_lev.c lspo_corridor
pub fn lspo_corridor(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    const WALLDIRS2I: [i32; 6] = [W_ANY, W_RANDOM, W_NORTH, W_WEST, W_EAST, W_SOUTH];
    world.create_des_coder();
    lcheck_param_table(lua, &mut args)?;
    let end = |room: &str, door: &str, wall: &str| -> Result<CorridorEnd, Error> {
        Ok(CorridorEnd {
            room: get_table_int(lua, &args, room)?,
            door: get_table_int(lua, &args, door)?,
            wall: WALLDIRS2I[get_table_option(lua, &args, wall, Some("all"), &WALLDIRS)?],
        })
    };
    let src = end("srcroom", "srcdoor", "srcwall")?;
    let dest = end("destroom", "destdoor", "destwall")?;
    world.create_corridor(src, dest);
    Ok(Vec::new())
}

/// C `lspo_random_corridors(L)`: `des.random_corridors()`.
// C: sp_lev.c lspo_random_corridors
pub fn lspo_random_corridors(
    _lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    _args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    let any = CorridorEnd {
        room: -1,
        door: -1,
        wall: -1,
    };
    world.create_corridor(any, any);
    Ok(Vec::new())
}

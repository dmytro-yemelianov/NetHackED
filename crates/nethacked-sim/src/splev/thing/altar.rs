//! `des.altar`: an altar, a temple's shrine or a high altar with its priest.

use nethacked_dungeon::room::rtype::TEMPLE;
use nethacked_dungeon::room::RoomType;
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_lua::{Error, Lua, Value};
use nethacked_types::{Alignment, Tile};

use super::packed;
use crate::monmove::isok;
use crate::splev::being::get_table_align;
use crate::splev::lua::args::*;
use crate::splev::lua::coord::get_table_xy_or_coord;
use crate::splev::lua::location::DRY;
use crate::world::SimulationWorld;

/// C `altar` (sp_lev.h).
struct AskedAltar {
    coord: i64,
    sp_amask: u32,
    /// 0 an altar, 1 a shrine, 2 a high altar, below 0 an altar or a shrine by chance.
    shrine: i32,
}

/// The god of an `altarmask` (align.h `AM_CHAOTIC` 1, `AM_NEUTRAL` 2, `AM_LAWFUL` 4).
// C: align.h Amask2align
fn amask_alignment(amask: u32) -> Alignment {
    match amask & 7 {
        1 => Alignment::Chaotic,
        2 => Alignment::Neutral,
        // C's macro takes 2 off what is not 4; a non-coaligned altar can have the mask 3
        3 | 4 => Alignment::Lawful,
        _ => Alignment::Unaligned,
    }
}

impl SimulationWorld {
    /// C `create_altar(a, croom)`: a shrine's altar is only one in a temple, and gets a priest.
    /// `None` is C's panic: the room has no bare floor.
    // C: sp_lev.c create_altar
    fn create_altar(&mut self, a: &AskedAltar, croom: Option<usize>) -> Option<()> {
        let is_temple = |w: &Self, r: usize| w.svr_room(r).is_some_and(|r| r.rtype == TEMPLE);
        let ((x, y), temple) = match croom {
            Some(croom) => {
                let at = self.get_free_room_loc(croom, a.coord)?;
                (at, Some(croom).filter(|&r| is_temple(self, r)))
            }
            None => {
                let (x, y) = self.get_location_coord(DRY, None, a.coord);
                let rooms = isok(x, y).map(|at| self.in_rooms(at, TEMPLE));
                let sproom = rooms.and_then(|r| r.first().copied());
                ((x, y), sproom.map(|s| usize::from(s - ROOMOFFSET)))
            }
        };
        // C would write outside of the level
        let Some(at) = isok(x, y) else {
            return Some(());
        };
        // check for existing features
        if !self.set_levltyp(at, Tile::altar(Alignment::Unaligned)) {
            return Some(());
        }
        let align = amask_alignment(self.sp_amask_to_amask(a.sp_amask));
        self.level.set_tile(at, Tile::altar(align));
        let shrine = match a.shrine {
            ..0 => self.rn2(2) as i32, // handle random case
            shrine => shrine,
        };
        let Some(room) = temple.filter(|_| shrine != 0) else {
            return Some(());
        };
        // Is it a shrine or sanctum?
        let lvl = self.u_uz();
        self.with_events(|w, events| w.priestini(lvl, room, at, shrine > 1, events));
        // high altar or sanctum
        let high = shrine == 2;
        let tile = if high {
            Tile::high_altar(align)
        } else {
            Tile::shrine(align)
        };
        self.level.set_tile(at, tile);
        self.level.flags.has_temple = true;
        if let Some(room) = self.svr_room_mut(room) {
            room.room_type = RoomType::Temple { alignment: align };
        }
        Some(())
    }
}

/// C `lspo_altar(L)`: `des.altar({ x =, y =, align =, type = })`.
// C: sp_lev.c lspo_altar
pub fn lspo_altar(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    const SHRINES: [&str; 3] = ["altar", "shrine", "sanctum"];
    world.create_des_coder();
    lcheck_param_table(lua, &mut args)?;
    let (x, y) = get_table_xy_or_coord(lua, &args)?;
    let sp_amask = get_table_align(lua, &args)?;
    // C's shrines2i[] is 0, 1, 2
    let shrine = get_table_option(lua, &args, "type", Some("altar"), &SHRINES)? as i32;
    let asked = AskedAltar {
        coord: packed(x, y),
        sp_amask,
        shrine,
    };
    let croom = world.coder_croom();
    let made = world.create_altar(&asked, croom);
    made.ok_or_else(|| Error::msg("get_free_room_loc:  can't find a place!"))?;
    Ok(Vec::new())
}

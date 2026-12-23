//! `des.trap`: a trap of a kind or a random one, and `rndtrap`.

use nethacked_lua::{Error, Lua, Value};
use nethacked_types::{Tile, TrapType};

use super::{packed, TRAP_TYPES};
use crate::mklev::{MktrapWhere, MKTRAP_MAZEFLAG, MKTRAP_NOSPIDERONWEB, MKTRAP_NOVICTIM};
use crate::mklev::{MKTRAP_SEEN, TRAPNUM};
use crate::monmove::isok;
use crate::monmove::traps::NO_TRAP;
use crate::splev::lua::args::*;
use crate::splev::lua::coord::{get_coord, get_table_xy_or_coord};
use crate::splev::lua::location::DRY;
use crate::world::SimulationWorld;

/// C `spltrap` (sp_lev.h).
struct AskedTrap {
    coord: i64,
    /// C's number of the type, -1 for a random one.
    typ: i32,
    spider_on_web: bool,
    seen: bool,
    novictim: bool,
    /// C `gl.launchplace`, which `lspo_trap` sets and clears again: the boulder's place from
    /// the trap, or a teleporter's destination on the map.
    launchplace: (i32, i32),
}

/// C `get_traptype_byname(trapname)`: `NO_TRAP` when no trap is called so.
// C: sp_lev.c get_traptype_byname
pub fn get_traptype_byname(trapname: &str) -> i32 {
    if trapname.eq_ignore_ascii_case("random") {
        return -1; // C's last row of trap_types[]
    }
    let mut rows = TRAP_TYPES.iter();
    let row = rows.find(|row| trapname.eq_ignore_ascii_case(row.0));
    row.map_or(NO_TRAP, |row| row.1.ttyp())
}

/// C `get_table_traptype_opt(L, name, defval)`: `defval` also when no trap is called so.
// C: sp_lev.c get_table_traptype_opt
fn get_table_traptype_opt(
    lua: &Lua<SimulationWorld>,
    args: &[Value],
    name: &str,
    defval: i32,
) -> Result<i32, Error> {
    let trapstr = get_table_name_opt(lua, args, name, Some(""))?.unwrap_or_default();
    Ok(match get_traptype_byname(&trapstr) {
        NO_TRAP => defval,
        typ => typ,
    })
}

impl SimulationWorld {
    /// C `rndtrap()`: a random trap for a special level, none that has no place there. `None`
    /// is C's `TRAPPED_DOOR` or `TRAPPED_CHEST`, of which `maketrap` makes nothing.
    // C: sp_lev.c rndtrap
    pub fn rndtrap(&mut self) -> Option<TrapType> {
        loop {
            let rtrap = TrapType::from_ttyp(self.rnd(TRAPNUM - 1) as i32)?;
            let fits = match rtrap {
                // no random holes on special levels
                TrapType::Hole | TrapType::VibratingSquare | TrapType::MagicPortal => false,
                TrapType::TrapDoor => self.can_dig_down(),
                TrapType::LevelTeleport | TrapType::Teleport => !self.level.no_teleport,
                TrapType::RollingBoulder | TrapType::RockFall => !self.in_endgame(),
                _ => true,
            };
            if fits {
                return Some(rtrap);
            }
        }
    }

    /// C `create_trap(t, croom)`. `None` is C's panic: the room has no bare floor.
    // C: sp_lev.c create_trap
    fn create_trap(&mut self, t: &AskedTrap, croom: Option<usize>) -> Option<()> {
        let vibrating = TrapType::VibratingSquare;
        if t.typ == vibrating.ttyp() {
            self.pick_vibrasquare_location();
            if let Some(at) = self.vibrating_square {
                self.with_events(|w, events| w.maketrap(at, vibrating, events));
            }
            return Some(());
        }
        let (x, y) = match croom {
            Some(croom) => self.get_free_room_loc(croom, t.coord)?,
            None => {
                let mut trycnt = 0;
                loop {
                    let (x, y) = self.get_location_coord(DRY, None, t.coord);
                    let tile = isok(x, y).map(|at| self.level.get_tile(at));
                    if !matches!(tile, Some(Tile::Stairs { .. } | Tile::Ladder { .. })) {
                        break (x, y);
                    }
                    trycnt += 1;
                    if trycnt > 100 {
                        return Some(());
                    }
                }
            }
        };
        let flag = |on: bool, flag: u32| if on { flag } else { 0 };
        let flags = MKTRAP_MAZEFLAG
            | flag(!t.spider_on_web, MKTRAP_NOSPIDERONWEB)
            | flag(t.seen, MKTRAP_SEEN)
            | flag(t.novictim, MKTRAP_NOVICTIM);
        let Some(tm) = isok(x, y) else {
            return Some(()); // C would look outside of the level
        };
        let place = MktrapWhere {
            croom: None,
            tm: Some(tm),
            launchplace: t.launchplace,
        };
        self.with_events(|w, events| w.mktrap_from(t.typ, flags, place, events));
        Some(())
    }
}

/// `lspo_trap`'s trap of a table.
// C: sp_lev.c lspo_trap
fn asked_trap(lua: &Lua<SimulationWorld>, args: &[Value]) -> Result<AskedTrap, Error> {
    let (x, y) = get_table_xy_or_coord(lua, args)?;
    let mut t = AskedTrap {
        coord: packed(x, y),
        typ: get_table_traptype_opt(lua, args, "type", -1)?,
        spider_on_web: get_table_boolean_opt(lua, args, "spider_on_web", 1)? != 0,
        seen: get_table_boolean_opt(lua, args, "seen", 0)? != 0,
        novictim: get_table_boolean_opt(lua, args, "victim", 1)? == 0,
        launchplace: (0, 0),
    };
    for name in ["launchfrom", "teledest"] {
        if let at @ Value::Table(_) = field(lua, args, name) {
            let (x, y) = get_coord(lua, &at)?.unwrap_or((-1, -1));
            t.launchplace = (x as i32, y as i32);
        }
    }
    Ok(t)
}

/// C `lspo_trap(L)`: `des.trap("hole", x, y)`, `des.trap("hole", { x, y })`, `des.trap("hole")`
/// or `des.trap({ type =, x =, y =, seen =, victim =, spider_on_web =, launchfrom =,
/// teledest = })`.
// C: sp_lev.c lspo_trap
pub fn lspo_trap(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    let named = |lua: &Lua<SimulationWorld>, v: &Value| -> Result<i32, Error> {
        let name = lua.check_str(Some(v), 1)?;
        Ok(get_traptype_byname(&String::from_utf8_lossy(&name)))
    };
    let plain = |typ: i32, (x, y): (i64, i64)| AskedTrap {
        coord: packed(x, y),
        typ,
        spider_on_web: true,
        seen: false,
        novictim: false,
        launchplace: (0, 0),
    };
    let asked = match &args[..] {
        [name @ Value::Str(_)] => plain(named(lua, name)?, (-1, -1)),
        [name @ Value::Str(_), at @ Value::Table(_)] => {
            let typ = named(lua, name)?;
            plain(typ, get_coord(lua, at)?.unwrap_or((-1, -1)))
        }
        [name, x, y] => {
            let typ = named(lua, name)?;
            let x = lua.check_int(Some(x), 2)?;
            plain(typ, (x, lua.check_int(Some(y), 3)?))
        }
        _ => {
            lcheck_param_table(lua, &mut args)?;
            asked_trap(lua, &args)?
        }
    };
    if asked.typ == NO_TRAP {
        return Err(nhl_error(lua, "Unknown trap type"));
    }
    let croom = world.coder_croom();
    let made = world.create_trap(&asked, croom);
    made.ok_or_else(|| Error::msg("get_free_room_loc:  can't find a place!"))?;
    Ok(Vec::new())
}

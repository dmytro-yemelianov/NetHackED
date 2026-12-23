//! C `sp_lev.c`: the start of a level file (`sp_level_coder_init`), `des.level_flags` and
//! `des.level_init`.

use nethacked_lua::{Error, Lua, Value};
use nethacked_types::{Coord, Tile};

use super::args::{
    get_table_boolean_opt, get_table_int_opt, get_table_mapchr_opt, get_table_option,
    lcheck_param_table, nhl_error,
};
use super::location::{X_MAZE_MAX, Y_MAZE_MAX};
use super::mapchr::{tile_of_typ, INVALID_TYPE, MOAT, ROOM, STONE};
use crate::splev::{LevInit, LvlInit, SpCoder, MAX_CONTAINMENT};
use crate::terrain::SetLit;
use crate::world::SimulationWorld;

/// C `BOOL_RANDOM` (sp_lev.h).
pub const BOOL_RANDOM: i32 = -1;

impl SimulationWorld {
    /// C `sp_level_coder_init()`: what every level file starts from.
    // C: sp_lev.c sp_level_coder_init
    fn sp_level_coder_init(&mut self) -> SpCoder {
        let making = self.making_mut();
        making.splev_init_present = false;
        making.icedpools = false;
        self.update_croom();
        let hell = self.in_hell(self.u_uz());
        let making = self.making_mut();
        making.container_obj = [None; MAX_CONTAINMENT];
        making.container_idx = 0;
        making.invent_carrying_monster = None;
        for column in &mut making.splev_map {
            column.fill(false);
        }
        let flags = &mut self.level.flags;
        flags.is_maze_lev = false;
        flags.temperature = i8::from(hell);
        flags.rndmongen = true;
        flags.deathdrops = true;
        self.reset_xystart_size();
        SpCoder {
            // allow flipping the level both ways
            allow_flips: 3,
            n_subroom: 1,
            ..SpCoder::default()
        }
    }

    // C: sp_lev.c create_des_coder
    pub fn create_des_coder(&mut self) {
        if self.making_mut().coder.is_none() {
            let coder = self.sp_level_coder_init();
            self.making_mut().coder = Some(coder);
        }
    }

    /// The coder, made when there is none: every function of `des` starts with C's
    /// `create_des_coder()`.
    pub fn coder_mut(&mut self) -> &mut SpCoder {
        self.create_des_coder();
        self.making_mut().coder.get_or_insert_default()
    }

    // C: sp_lev.c lvlfill_maze_grid
    fn lvlfill_maze_grid(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, filling: i8) {
        let corrmaze = self.level.flags.corrmaze;
        let filling = tile_of_typ(filling).unwrap_or(Tile::Stone);
        for x in x1..=x2 {
            for y in y1..=y2 {
                let stone = corrmaze || y < 2 || (x % 2 != 0 && y % 2 != 0);
                let tile = if stone { Tile::Stone } else { filling.clone() };
                let at = Coord::new_unchecked(x as usize, y as usize);
                self.level.set_tile(at, tile);
            }
        }
    }

    // C: sp_lev.c lvlfill_solid
    pub(crate) fn lvlfill_solid(&mut self, filling: i8, lit: i16) {
        // C's set_levltyp refuses what is no type of a square
        let Some(filling) = tile_of_typ(filling) else {
            return;
        };
        // C's `lit` is one bit
        let lit = SetLit::To(lit & 1 != 0);
        for x in 2..=X_MAZE_MAX {
            for y in 0..=Y_MAZE_MAX {
                let at = Coord::new_unchecked(x as usize, y as usize);
                if !self.set_levltyp_lit(at, filling.clone(), lit) {
                    continue;
                }
                if let Some(sq) = self.level.sq.get_mut(&at) {
                    (sq.horizontal, sq.roomno, sq.edge) = (false, 0, false);
                }
            }
        }
    }

    // C: sp_lev.c splev_initlev
    fn splev_initlev(&mut self, linit: &mut LevInit) {
        let mut random_lit = |world: &mut Self| {
            if i32::from(linit.lit) == BOOL_RANDOM {
                linit.lit = world.rn2(2) as i16;
            }
        };
        match linit.init_style {
            LvlInit::None => {}
            LvlInit::SolidFill => {
                random_lit(self);
                self.lvlfill_solid(linit.filling, linit.lit);
            }
            LvlInit::MazeGrid => {
                self.lvlfill_maze_grid(2, 0, X_MAZE_MAX, Y_MAZE_MAX, linit.bg);
            }
            LvlInit::Maze => {
                self.create_maze(linit.corrwid, linit.wallthick, linit.rm_deadends);
            }
            LvlInit::Rogue => self.with_events(|world, events| world.makeroguerooms(events)),
            LvlInit::Mines => {
                random_lit(self);
                if linit.filling > -1 {
                    self.lvlfill_solid(linit.filling, 0);
                }
                linit.icedpools = self.making_mut().icedpools;
                self.mkmap(linit);
            }
            LvlInit::Swamp => {
                random_lit(self);
                self.lvlfill_swamp(linit.fg, linit.bg, linit.lit as i8);
            }
        }
    }

    /// Whether `s` is a word of `des.level_flags`; it is then done.
    // C: sp_lev.c lspo_level_flags
    fn level_flag(&mut self, s: &str) -> bool {
        let level = &mut self.level;
        let flags = &mut level.flags;
        match s {
            "noteleport" => level.no_teleport = true,
            "hardfloor" => flags.hardfloor = true,
            "nommap" => flags.nommap = true,
            "shortsighted" => level.shortsighted = true,
            "arboreal" => flags.arboreal = true,
            "mazelevel" => flags.is_maze_lev = true,
            "shroud" => flags.hero_memory = true,
            "graveyard" => flags.graveyard = true,
            "icedpools" => self.making_mut().icedpools = true,
            "corrmaze" => flags.corrmaze = true,
            "premapped" => self.coder_mut().premapped = 1,
            "solidify" => self.coder_mut().solidify = true,
            "sokoban" => flags.sokoban_rules = true,
            "inaccessibles" => self.coder_mut().check_inaccessibles = true,
            "noflipx" => self.coder_mut().allow_flips &= !2,
            "noflipy" => self.coder_mut().allow_flips &= !1,
            "noflip" => self.coder_mut().allow_flips = 0,
            "temperate" => flags.temperature = 0,
            "hot" => flags.temperature = 1,
            "cold" => flags.temperature = -1,
            "nomongen" => flags.rndmongen = false,
            "nodeathdrops" => flags.deathdrops = false,
            "noautosearch" => flags.noautosearch = true,
            "fumaroles" => flags.fumaroles = true,
            "stormy" => flags.stormy = true,
            _ => return false,
        }
        true
    }
}

/// C `lspo_level_flags(L)`: `des.level_flags("noteleport", ...)`, in any case of letters.
// C: sp_lev.c lspo_level_flags
pub fn lspo_level_flags(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    if args.is_empty() {
        return Err(nhl_error(lua, "expected string params"));
    }
    for (arg, n) in args.iter().zip(1..) {
        let s = String::from_utf8_lossy(&lua.check_str(Some(arg), n)?).into_owned();
        if !world.level_flag(&s.to_ascii_lowercase()) {
            return Err(nhl_error(lua, &format!("Unknown level flag {s}")));
        }
    }
    Ok(Vec::new())
}

/// C `lspo_level_init(L)`: `des.level_init({ style = "solidfill", fg = " " })`.
// C: sp_lev.c lspo_level_init
pub fn lspo_level_init(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    const STYLES: [&str; 6] = ["solidfill", "mazegrid", "maze", "rogue", "mines", "swamp"];
    const STYLES2I: [LvlInit; 6] = [
        LvlInit::SolidFill,
        LvlInit::MazeGrid,
        LvlInit::Maze,
        LvlInit::Rogue,
        LvlInit::Mines,
        LvlInit::Swamp,
    ];
    world.create_des_coder();
    lcheck_param_table(lua, &mut args)?;
    world.making_mut().splev_init_present = true;

    let style = get_table_option(lua, &args, "style", Some("solidfill"), &STYLES)?;
    let init_style = STYLES2I[style];
    let fg = get_table_mapchr_opt(lua, world, &args, "fg", ROOM)?;
    let bg = get_table_mapchr_opt(lua, world, &args, "bg", INVALID_TYPE)?;
    let mut init_lev = LevInit {
        init_style,
        fg,
        bg: match bg {
            INVALID_TYPE if init_style == LvlInit::Swamp => MOAT,
            INVALID_TYPE => STONE,
            bg => bg,
        },
        smoothed: get_table_boolean_opt(lua, &args, "smoothed", 0)? != 0,
        joined: get_table_boolean_opt(lua, &args, "joined", 0)? != 0,
        lit: get_table_boolean_opt(lua, &args, "lit", BOOL_RANDOM)? as i16,
        walled: get_table_boolean_opt(lua, &args, "walled", 0)? as i16,
        filling: get_table_mapchr_opt(lua, world, &args, "filling", fg)?,
        corrwid: get_table_int_opt(lua, &args, "corrwid", -1)?,
        wallthick: get_table_int_opt(lua, &args, "wallthick", -1)?,
        rm_deadends: get_table_boolean_opt(lua, &args, "deadends", 1)? == 0,
        ..LevInit::default()
    };
    world.coder_mut().lvl_is_joined = init_lev.joined;
    world.splev_initlev(&mut init_lev);
    Ok(Vec::new())
}

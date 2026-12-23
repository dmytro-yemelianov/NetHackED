//! What lives while a level is made and is not saved (the globals of `sp_lev.c` and `mklev.c`),
//! and the two of them C saves.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::ItemKindId;
use nethacked_types::{LevelRegionType, COLNO, ROWNO};
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;
use crate::splev::selection::FloodChk;
use crate::world::SimulationWorld;

/// C `MAX_NESTED_ROOMS` (sp_lev.h): the deepest nest of subrooms.
pub const MAX_NESTED_ROOMS: usize = 5;
/// C `MAX_CONTAINMENT` (sp_lev.c): the deepest nest of containers.
pub const MAX_CONTAINMENT: usize = 10;

/// C `struct achievement_tracking` (context.h), its prizes: the objects that count as an
/// achievement when picked up. A type of `None` is C's 0.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Achieveo {
    pub mines_prize_oid: u32,
    pub mines_prize_otyp: Option<ItemKindId>,
    pub soko_prize_oid: u32,
    pub soko_prize_otyp: Option<ItemKindId>,
}

impl Achieveo {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// C's rectangle `inarea` or `delarea` of a `lev_region`, inclusive.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RegionArea {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

/// C `lev_region` (hack.h): a region of arrival, of a branch or of a portal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LevRegion {
    pub inarea: RegionArea,
    pub delarea: RegionArea,
    /// The area is in level coordinates, not the map's.
    pub in_islev: bool,
    pub del_islev: bool,
    pub rtype: LevelRegionType,
    /// C `rname`: the level a portal leads to.
    pub rname: Option<String>,
}

/// C `enum lvlinit_types` (sp_lev.h).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LvlInit {
    #[default]
    None,
    SolidFill,
    MazeGrid,
    Maze,
    Mines,
    Rogue,
    Swamp,
}

/// C `lev_init` (sp_lev.h): what `des.level_init` asks for. `filling`, `fg` and `bg` are C's
/// numbers of `levl[x][y].typ`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LevInit {
    pub init_style: LvlInit,
    pub flags: i64,
    pub filling: i8,
    pub init_present: bool,
    pub padding: bool,
    pub fg: i8,
    pub bg: i8,
    pub smoothed: bool,
    pub joined: bool,
    pub lit: i16,
    pub walled: i16,
    pub icedpools: bool,
    pub corrwid: i32,
    pub wallthick: i32,
    pub rm_deadends: bool,
}

/// C `struct sp_coder` (sp_lev.h); its rooms are indices of `svr.rooms`
/// (`DungeonLevel::room`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpCoder {
    pub premapped: i32,
    pub solidify: bool,
    pub croom: Option<usize>,
    pub room_stack: i32,
    pub tmproomlist: [Option<usize>; MAX_NESTED_ROOMS + 1],
    pub failed_room: [bool; MAX_NESTED_ROOMS + 1],
    pub n_subroom: i32,
    pub lvl_is_joined: bool,
    pub check_inaccessibles: bool,
    pub allow_flips: i32,
}

/// The globals of a level in the making. Each starts as C's static does, zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelMaking {
    /// `gl.lregions`; `gn.num_lregions` is its length.
    pub lregions: Vec<LevRegion>,
    /// `gx.xstart`, `gy.ystart`, `gx.xsize`, `gy.ysize`: the part of the level a map takes.
    pub xstart: i32,
    pub ystart: i32,
    pub xsize: i32,
    pub ysize: i32,
    /// The `lev_init` of `des.level_init` (the card's `gs.splev_ini`).
    pub splev_ini: Option<LevInit>,
    /// `gi.in_mk_themerooms`.
    pub in_mk_themerooms: bool,
    /// `gt.themeroom_failed`.
    pub themeroom_failed: bool,
    /// `gr.ransacked`: Orcish Town was ransacked.
    pub ransacked: bool,
    /// `gc.coder`.
    pub coder: Option<SpCoder>,
    /// `splev_init_present`.
    pub splev_init_present: bool,
    pub icedpools: bool,
    /// `SpLev_Map[x][y]`: the squares the file's map set.
    pub splev_map: Vec<Vec<bool>>,
    /// `container_obj`: the containers being filled, the innermost last.
    pub container_obj: [Option<ItemId>; MAX_CONTAINMENT],
    /// `container_idx`: the next free place of `container_obj`.
    pub container_idx: usize,
    /// `invent_carrying_monster`.
    pub invent_carrying_monster: Option<ActorId>,
    /// C's environment variables `THEMERM` and `THEMERMFILL` (nhlua.c
    /// `nhl_get_debug_themerm_name`): the themed room and the filling a test forces.
    pub themerm: Option<String>,
    pub themermfill: Option<String>,
    /// `selection_flood_check_func` (`set_selection_floodfillchk`).
    pub floodfill_chk: Option<FloodChk>,
    /// `floodfillchk_match_under_typ`.
    pub floodfill_under_typ: i16,
    /// What the host functions told while a file ran: they are given no list of events, so
    /// `load_special` moves these to its caller's.
    pub events: Vec<GameEvent>,
    /// The objects a running file was given (C's `lua_ref_cnt` above 0): `nhl_done` frees those
    /// that are on no list then.
    pub lua_objs: Vec<ItemId>,
}

impl Default for LevelMaking {
    fn default() -> Self {
        Self {
            lregions: Vec::new(),
            xstart: 0,
            ystart: 0,
            xsize: 0,
            ysize: 0,
            splev_ini: None,
            in_mk_themerooms: false,
            themeroom_failed: false,
            ransacked: false,
            coder: None,
            splev_init_present: false,
            icedpools: false,
            splev_map: vec![vec![false; ROWNO]; COLNO],
            container_obj: [None; MAX_CONTAINMENT],
            container_idx: 0,
            invent_carrying_monster: None,
            themerm: None,
            themermfill: None,
            floodfill_chk: None,
            floodfill_under_typ: 0,
            events: Vec::new(),
            lua_objs: Vec::new(),
        }
    }
}

impl SimulationWorld {
    /// The level in the making, begun if there is none.
    pub fn making_mut(&mut self) -> &mut LevelMaking {
        self.making.get_or_insert_default()
    }
}

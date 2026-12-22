//! C's `NhRegion` (region.h): a gas cloud or a force field on a level.

use serde::{Deserialize, Serialize};

/// C `REG_HERO_INSIDE`, `REG_NOT_HEROS` (region.h): bits of `player_flags`.
pub const REG_HERO_INSIDE: u32 = 0x01;
pub const REG_NOT_HEROS: u32 = 0x02;

/// C `NhRect`: inclusive corners.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NhRect {
    pub lx: i16,
    pub ly: i16,
    pub hx: i16,
    pub hy: i16,
}

/// C `NhRegion`, its fields by their C names. A `*_f` is C's index into
/// its callback table, -1 for none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NhRegion {
    pub bounding_box: NhRect,
    /// `rects`, `nrects`.
    pub rects: Vec<NhRect>,
    pub attach_2_u: bool,
    /// The monster the region moves with, C's `m_id`; 0 is none.
    pub attach_2_m: u32,
    pub enter_msg: Option<String>,
    pub leave_msg: Option<String>,
    /// Turns to live; -1 is for ever.
    pub ttl: i64,
    pub expire_f: i16,
    pub can_enter_f: i16,
    pub enter_f: i16,
    pub can_leave_f: i16,
    pub leave_f: i16,
    pub inside_f: i16,
    pub player_flags: u32,
    /// `monsters`, `n_monst`: who is inside.
    pub monsters: Vec<u32>,
    pub visible: bool,
    pub glyph: i32,
    /// `arg`: a cloud's damage.
    pub arg: i32,
}

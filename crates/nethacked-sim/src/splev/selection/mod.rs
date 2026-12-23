//! C `selvar.c` and `nhlsel.c`: selections of squares. E1's.

use crate::world::NhRect;

pub mod lua;
mod vars;

pub use vars::FloodChk;

/// C `struct selectionvar` (hack.h): a set of squares.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub wid: i32,
    pub hei: i32,
    pub bounds_dirty: bool,
    /// Use `selection_getbounds`.
    pub bounds: NhRect,
    /// `map`, a byte a square, the rows one after another.
    pub map: Vec<u8>,
}

//! C `sp_lev.c`: a piece of map given as text. L2's.

use crate::monmove::isok;
use crate::splev::lua::mapchr::{splev_chr2typ, INVALID_TYPE, MAX_TYPE, STONE};
use crate::world::SimulationWorld;

/// C `MAP_Y_LIM` (sp_lev.h).
const MAP_Y_LIM: i32 = 21;

/// C `struct mapfragment` (sp_lev.h).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapFragment {
    pub wid: i32,
    pub hei: i32,
    /// The rows one after another, each with its newline.
    pub data: Vec<u8>,
}

impl MapFragment {
    /// The digits of the text, which number its columns and rows, are no part of the map.
    // C: sp_lev.c mapfrag_fromstr
    pub fn mapfrag_fromstr(str: &str) -> Option<MapFragment> {
        let data: Vec<u8> = str.bytes().filter(|c| !c.is_ascii_digit()).collect();
        // C's str_lines_maxlen
        let wid = data.split(|&c| c == b'\n').map(<[u8]>::len).max();
        let newlines = data.iter().filter(|&&c| c == b'\n').count();
        // a last line without its newline counts
        let hei = newlines as i32 + i32::from(data.last().is_some_and(|&c| c != b'\n'));
        (hei <= MAP_Y_LIM + 1).then(|| MapFragment {
            wid: wid.unwrap_or(0) as i32,
            hei,
            data,
        })
    }

    // C: sp_lev.c mapfrag_free
    pub fn mapfrag_free(mf: &mut Option<MapFragment>) {
        *mf = None;
    }

    /// C's `typ` of the character at `x`, `y`. Where C panics, outside the piece, no type.
    // C: sp_lev.c mapfrag_get
    pub fn mapfrag_get(&self, x: i32, y: i32) -> i8 {
        if y < 0 || x < 0 || y > self.hei - 1 || x > self.wid - 1 {
            return INVALID_TYPE;
        }
        // as C: the rows are taken to be of one length
        let at = (y * (self.wid + 1) + x) as usize;
        let c = self.data.get(at).copied();
        c.map_or(INVALID_TYPE, |c| splev_chr2typ(c.into()))
    }

    // C: sp_lev.c mapfrag_canmatch
    pub fn mapfrag_canmatch(&self) -> bool {
        self.wid % 2 != 0 && self.hei % 2 != 0
    }

    /// Why a piece cannot be looked for; `mf` is what [`Self::mapfrag_fromstr`] gave.
    // C: sp_lev.c mapfrag_error
    pub fn mapfrag_error(mf: Option<&MapFragment>) -> Option<&'static str> {
        let Some(mf) = mf else {
            return Some("mapfragment error");
        };
        if !mf.mapfrag_canmatch() {
            return Some("mapfragment needs to have odd height and width");
        }
        // C's TYP_CANNOT_MATCH
        let center = mf.mapfrag_get(mf.wid / 2, mf.hei / 2);
        matches!(center, MAX_TYPE | INVALID_TYPE)
            .then_some("mapfragment center must be valid terrain")
    }

    /// Whether the level is as the piece round `x`, `y`.
    // C: sp_lev.c mapfrag_match
    pub fn mapfrag_match(&self, world: &SimulationWorld, x: i32, y: i32) -> bool {
        let (w, h) = (self.wid / 2, self.hei / 2);
        (-w..=w).all(|rx| {
            (-h..=h).all(|ry| {
                let mapc = self.mapfrag_get(rx + w, ry + h);
                let levc =
                    isok(x + rx, y + ry).map_or(STONE, |c| world.level.get_tile(c).typ() as i8);
                world.match_maptyps(mapc.into(), levc.into())
            })
        })
    }
}

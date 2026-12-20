//! What a step drew for a moment and the map does not keep: the path of a
//! ray and the squares of a blast (C `tmp_at(DISP_BEAM, ...)` to
//! `tmp_at(DISP_END, 0)`). A frontend draws each effect over the map, in
//! order, then lets it go.
//!
//! The engine gives the ray as [`GameEvent::RayDrawn`] and the blast as
//! [`GameEvent::ExplosionDrawn`].

use nethacked_data::symbols::{cmap, MAP_SYMS};
use nethacked_sim::{Coord, GameEvent};
use serde::{Deserialize, Serialize};

use crate::screen::{Cell, CellKind};

/// One thing drawn over the map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenEffect {
    /// The squares of a ray in the order it flew, each with C's beam symbol
    /// (`|`, `-`, `\`, `/` by direction) and colour (by kind of ray).
    Ray { squares: Vec<(Coord, Cell)> },
    /// The squares of a blast, columns first, each with its part of C's
    /// explosion symbols (`S_expl_tl` to `S_expl_br`) and the colour of its
    /// kind (`explode_color`).
    Explosion { squares: Vec<(Coord, Cell)> },
}

impl ScreenEffect {
    /// The squares of the effect in the order they are drawn, each with its
    /// cell: a frontend draws an effect by this, not by its variant.
    pub fn squares(&self) -> &[(Coord, Cell)] {
        match self {
            ScreenEffect::Ray { squares } | ScreenEffect::Explosion { squares } => squares,
        }
    }
}

/// C `zapcolors[]` (display.c:2664), from `enum zap_colors` (display.h:280):
/// missile, fire, frost, sleep, death, lightning, poison gas, acid.
fn zap_color(beam: u8) -> u8 {
    // C display.h:280 `enum zap_colors`, from color.h (HI_ZAP is bright blue)
    const ZAP_COLOR_MISSILE: u8 = 12;
    const ZAP_COLOR_FIRE: u8 = 9;
    const ZAP_COLOR_FROST: u8 = 15;
    const ZAP_COLOR_DEATH: u8 = 0;
    const ZAP_COLOR_POISON_GAS: u8 = 2;
    const ZAP_COLOR_ACID: u8 = 11;
    match beam {
        0 | 3 => ZAP_COLOR_MISSILE, // missile, sleep
        1 => ZAP_COLOR_FIRE,
        2 | 5 => ZAP_COLOR_FROST, // frost, lightning
        4 => ZAP_COLOR_DEATH,
        6 => ZAP_COLOR_POISON_GAS,
        _ => ZAP_COLOR_ACID,
    }
}

/// One square of a ray from C's zap glyph `(beam << 2) | dir`
/// (`zapdir_to_glyph` less `GLYPH_ZAP_OFF`), as `mapglyph` shows it.
// C: mapglyph.c (GLYPH_ZAP_OFF)
fn zap_cell(glyph: u8) -> Cell {
    Cell {
        ch: MAP_SYMS[cmap::S_vbeam + usize::from(glyph & 3)].symbol,
        kind: CellKind::Zap,
        color: zap_color(glyph >> 2),
        pet: false,
    }
}

/// C `explodecolors[]` (display.c:2671), from `enum explode_colors`
/// (display.h:337): dark, noxious, muddy, wet, magical, fiery, frosty.
fn explode_color(expltype: u8) -> u8 {
    // C display.h:337 `enum explode_colors`, from color.h
    const CLR_BLACK: u8 = 0;
    const CLR_GREEN: u8 = 2;
    const CLR_BROWN: u8 = 3;
    const CLR_BLUE: u8 = 4;
    const CLR_MAGENTA: u8 = 5;
    const CLR_ORANGE: u8 = 9;
    const CLR_WHITE: u8 = 15;
    match expltype {
        0 => CLR_BLACK,
        1 => CLR_GREEN,
        2 => CLR_BROWN,
        3 => CLR_BLUE,
        4 => CLR_MAGENTA,
        5 => CLR_ORANGE,
        _ => CLR_WHITE,
    }
}

/// One square of a blast: `part` is its offset from `S_expl_tl`, as
/// `mapglyph` shows `explosion_to_glyph(expltype, idx)`.
// C: display.c (GLYPH_EXPLODE_*_OFF)
fn explosion_cell(expltype: u8, part: u8) -> Cell {
    Cell {
        ch: MAP_SYMS[cmap::S_expl_tl + usize::from(part)].symbol,
        kind: CellKind::Zap,
        color: explode_color(expltype),
        pet: false,
    }
}

/// The effects of the events of a step, in order.
pub fn effects_of(events: &[GameEvent]) -> Vec<ScreenEffect> {
    events
        .iter()
        .filter_map(|e| match e {
            GameEvent::RayDrawn { squares } => Some(ScreenEffect::Ray {
                squares: squares.iter().map(|&(c, g)| (c, zap_cell(g))).collect(),
            }),
            GameEvent::ExplosionDrawn { expltype, squares } => Some(ScreenEffect::Explosion {
                squares: squares
                    .iter()
                    .map(|&(c, part)| (c, explosion_cell(*expltype, part)))
                    .collect(),
            }),
            _ => None,
        })
        .collect()
}

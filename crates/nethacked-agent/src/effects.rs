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
use nethacked_data::NO_COLOR;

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

    /// The same effect with no colour, as the Rogue level shows it.
    // C: display.c reset_glyphmap
    pub(crate) fn uncolour(&mut self) {
        let (Self::Ray { squares } | Self::Explosion { squares }) = self;
        squares.iter_mut().for_each(|(_, c)| c.color = NO_COLOR);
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
    const EXPLODE_COLOR_DARK: u8 = 0; // CLR_BLACK
    const EXPLODE_COLOR_NOXIOUS: u8 = 2; // CLR_GREEN
    const EXPLODE_COLOR_MUDDY: u8 = 3; // CLR_BROWN
    const EXPLODE_COLOR_WET: u8 = 4; // CLR_BLUE
    const EXPLODE_COLOR_MAGICAL: u8 = 5; // CLR_MAGENTA
    const EXPLODE_COLOR_FIERY: u8 = 9; // CLR_ORANGE
    const EXPLODE_COLOR_FROSTY: u8 = 15; // CLR_WHITE
    match expltype {
        0 => EXPLODE_COLOR_DARK,
        1 => EXPLODE_COLOR_NOXIOUS,
        2 => EXPLODE_COLOR_MUDDY,
        3 => EXPLODE_COLOR_WET,
        4 => EXPLODE_COLOR_MAGICAL,
        5 => EXPLODE_COLOR_FIERY,
        _ => EXPLODE_COLOR_FROSTY,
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

//! The symbol set of the level the hero is on: the Rogue level draws with
//! C's `rogue_syms`, and an altar takes the colour of its god.

use nethacked_data::symbols::{cmap::S_altar, ALTAR_COLORS, MAP_SYMS, OBJECT_CLASS_SYMS};
use nethacked_types::{Alignment, Coord, ItemClass};

use crate::SimulationWorld;

impl SimulationWorld {
    /// The symbol and colour of map symbol `sym` (a `cmap` index) here.
    // C: symbols.c init_rogue_symbols, assign_graphics
    pub fn cmap_glyph(&self, sym: usize) -> (char, u8) {
        let row = &MAP_SYMS[sym];
        match self.is_rogue_level() {
            true => (row.rogue_symbol, row.color),
            false => (row.symbol, row.color),
        }
    }

    /// [`Self::cmap_glyph`] of the terrain at `c`.
    // C: display.c back_to_glyph
    pub(crate) fn ground_glyph(&self, sym: usize, c: Coord) -> (char, u8) {
        let glyph = self.cmap_glyph(sym);
        match self.level.get_tile(c).altar_of() {
            Some(altar) if sym == S_altar => (glyph.0, altar_color(altar)),
            _ => glyph,
        }
    }

    /// The symbol of an object of `class` here.
    // C: drawing.c def_oc_syms, def_r_oc_syms
    pub fn class_symbol(&self, class: ItemClass) -> char {
        let row = OBJECT_CLASS_SYMS.iter().find(|o| o.class == class);
        match row {
            Some(o) if self.is_rogue_level() => o.rogue_symbol,
            _ => class.symbol(),
        }
    }
}

/// The colour of an altar to `align`, a high one if `sanctum`.
// C: display.h altar_to_glyph, enum altar_colors
pub(crate) fn altar_color((align, sanctum): (Alignment, bool)) -> u8 {
    let [unaligned, chaotic, neutral, lawful, other] = ALTAR_COLORS;
    match align {
        _ if sanctum => other,
        Alignment::Lawful => lawful,
        Alignment::Neutral => neutral,
        Alignment::Chaotic => chaotic,
        Alignment::Unaligned => unaligned,
    }
}

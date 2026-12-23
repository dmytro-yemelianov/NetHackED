//! C display symbols and colours, generated from
//! `data/nethack-5.0/{object_classes,monster_classes,map_symbols,colors}.toml`.

use crate::{ItemKindId, MonsterSpeciesId};
use nethacked_types::ItemClass;

/// One row of C `def_oc_syms[]`: an object class's symbol and texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectClassSym {
    pub class: ItemClass,
    pub symbol: char,
    /// The symbol on the Rogue level (C `def_r_oc_syms[]`).
    pub rogue_symbol: char,
    /// The class name `object_detect()` uses ("weapons").
    pub name: &'static str,
    /// What `do_look()` says ("weapon").
    pub explain: &'static str,
}

/// One row of C `def_monsyms[]`: a monster class's symbol and explanation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonsterClassSym {
    /// The C base name, lower case (`S_ANT` is `"ant"`).
    pub class: &'static str,
    pub symbol: char,
    pub explain: &'static str,
}

/// One row of C `defsyms[]`: a map symbol (`S_*`), its explanation and colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapSym {
    /// The C name (`"S_vcdoor"`).
    pub name: &'static str,
    pub symbol: char,
    /// The symbol on the Rogue level (C `init_rogue_symbols`).
    pub rogue_symbol: char,
    pub explain: &'static str,
    /// C colour index (`include/color.h`).
    pub color: u8,
}

include!("generated/symbols.rs");

/// The symbol and colour of map symbol `s` (a [`cmap`] index).
pub fn map_glyph(s: usize) -> (char, u8) {
    let sym = &MAP_SYMS[s];
    (sym.symbol, sym.color)
}

/// C `mons[id].mcolor`.
pub fn monster_color(id: MonsterSpeciesId) -> u8 {
    crate::monsters::MONSTER_COLORS[id.index()]
}

/// C `objects[id].oc_color`; an artifact has its base object's colour.
pub fn item_color(id: ItemKindId) -> u8 {
    crate::items::ITEM_COLORS[id.index()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ItemKindId, MonsterSpeciesId, BESTIARY};

    #[test]
    fn item_class_symbols_match_def_oc_syms() {
        assert_eq!(OBJECT_CLASS_SYMS.len(), 17);
        for row in OBJECT_CLASS_SYMS {
            assert_eq!(row.class.symbol(), row.symbol, "{:?}", row.class);
        }
    }

    #[test]
    fn every_monster_glyph_is_a_monster_class_symbol() {
        for m in BESTIARY {
            assert!(
                MONSTER_CLASS_SYMS.iter().any(|c| c.symbol == m.glyph),
                "{}",
                m.name
            );
        }
    }

    #[test]
    fn tables_follow_c() {
        // defsym.h: PCHAR2(15, '+', S_vcdoor, ..., CLR_BROWN); PCHAR(20, '.', S_darkroom, ..., CLR_BLACK)
        assert_eq!(map_glyph(cmap::S_vcdoor), ('+', 3));
        assert_eq!(MAP_SYMS[cmap::S_stone].explain, "stone");
        assert_eq!(cmap::S_darkroom, 20);
        assert_eq!(monster_color(MonsterSpeciesId::JACKAL), 3); // CLR_BROWN
        assert_eq!(item_color(ItemKindId::DAGGER), 6); // HI_METAL
        assert_eq!(item_color(ItemKindId::ART_EXCALIBUR), 6); // its LONG_SWORD's
    }
}

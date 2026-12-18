//! The `level looks` line: the looks C shuffled at the start of the game
//! (`init_objects`, o_init.c: the shuffle of descriptions and the gem colors).
//! It lists each kind whose `oc_descr_idx` is not its own, as `otyp:descr_idx`.
//! A name that depends on a look (`m_dowear` says "a granite ring") is wrong
//! without it. C's shuffle moves a kind's toughness and color with its description,
//! and its material too where it shuffles a whole class (o_init.c:131-146), so
//! the line is all the loader needs: each of the four comes from the kind whose
//! description the shuffled kind shows.

use super::loader::Loader;
use super::state::StateLine;
use crate::world::SimulationWorld;
use nethacked_data::object_tables::SHUFFLE_CLASSES;
use nethacked_data::{objclass, ItemClass, ObjIdx};

impl Loader {
    /// A `level looks` line: every kind has its own look again, then the
    /// listed kinds take theirs. The numbers are C's `otyp`; one the engine does not
    /// have is an error.
    pub(super) fn level_looks(&mut self, line: &StateLine) {
        let pairs: Vec<(u16, u16)> = line.words[1..]
            .iter()
            .map(|w| {
                let (k, d) = w
                    .split_once(':')
                    .unwrap_or_else(|| panic!("level looks: {w} is not otyp:descr_idx"));
                let n = |s: &str| {
                    s.parse::<u16>()
                        .unwrap_or_else(|_| panic!("level looks: {w} is not a number pair"))
                };
                (n(k), n(d))
            })
            .collect();
        apply_looks(&mut self.world, &pairs);
    }
}

// C: o_init.c shuffle, randomize_gem_colors (COPY_OBJ_DESCR)
fn apply_looks(w: &mut SimulationWorld, pairs: &[(u16, u16)]) {
    // every kind has its own look, toughness, color and material again
    for idx in ObjIdx::all() {
        let own = objclass(idx);
        w.set_oc_descr_idx_at(idx, idx);
        w.set_oc_tough_at(idx, own.tough);
        w.set_oc_color_at(idx, own.color);
        w.set_oc_material_at(idx, own.material);
    }
    // C's numbers (`otyp`) are the engine's object index plus 18
    let kind = |c: u16| {
        ObjIdx::from_c_otyp(c).unwrap_or_else(|| panic!("level looks: {c} is not an object"))
    };
    for (kind_c, descr_c) in pairs {
        let (k, d) = (kind(*kind_c), kind(*descr_c));
        let (own, look) = (objclass(k), objclass(d));
        w.set_oc_descr_idx_at(k, d);
        w.set_oc_color_at(k, look.color);
        // a gem that took another's look (COPY_OBJ_DESCR) keeps its toughness
        if own.class != ItemClass::Gem {
            w.set_oc_tough_at(k, look.tough);
        }
        if SHUFFLE_CLASSES.contains(&own.class) {
            w.set_oc_material_at(k, look.material);
        }
    }
}

/// The `level looks` line of the world: each kind whose look is not its own.
pub(super) fn looks_line(w: &SimulationWorld) -> String {
    let mut out = "level looks".to_string();
    for idx in ObjIdx::all() {
        let d = w.oc_descr_idx_at(idx);
        if d != idx {
            out += &format!(" {}:{}", idx.c_otyp(), d.c_otyp());
        }
    }
    out
}

//! The `level looks` line: the looks C shuffled at the start of the game
//! (`init_objects`, o_init.c: the shuffle of descriptions and the gem colors).
//! It lists each kind whose `oc_descr_idx` is not its own, as `otyp:descr_idx`.
//! A name that depends on a look (`m_dowear` says "a granite ring") is wrong
//! without it.

use super::loader::Loader;
use super::state::StateLine;
use crate::world::SimulationWorld;
use nethacked_data::ObjIdx;

impl Loader {
    /// A `level looks` line: every kind has its own look again, then the
    /// listed kinds take theirs. Kinds the engine does not have are an error.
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

fn apply_looks(w: &mut SimulationWorld, pairs: &[(u16, u16)]) {
    let all: Vec<ObjIdx> = ObjIdx::all().collect();
    for idx in &all {
        w.set_oc_descr_idx_at(*idx, *idx);
    }
    for (kind, descr) in pairs {
        assert!(
            all.iter().any(|i| i.0 == *kind) && all.iter().any(|i| i.0 == *descr),
            "level looks {kind}:{descr}: no such kind"
        );
        w.set_oc_descr_idx_at(ObjIdx(*kind), ObjIdx(*descr));
    }
}

/// The `level looks` line of the world: each kind whose look is not its own.
pub(super) fn looks_line(w: &SimulationWorld) -> String {
    let mut out = "level looks".to_string();
    for idx in ObjIdx::all() {
        let d = w.oc_descr_idx_at(idx);
        if d != idx {
            out += &format!(" {}:{}", idx.0, d.0);
        }
    }
    out
}

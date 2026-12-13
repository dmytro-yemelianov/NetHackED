//! Which monster (C2; C makemon.c `rndmonst`).

use std::sync::Arc;

use nethacked_core::genocide::is_genocided;
use nethacked_data::generation::rndmonst_adj;
use nethacked_data::MonsterDef;

use crate::mkobj::species::Mndx;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `rndmonst()` (makemon.c): a random species for the level, by
    /// difficulty, frequency and alignment. Stub (C2): today's choice, which
    /// leaves out extinct species no more than the genocided.
    // C: makemon.c rndmonst
    pub fn rndmonst(&mut self) -> Option<Mndx> {
        self.entered_stub("rndmonst");
        let place = self.birthplace();
        let rules = Arc::clone(&self.ruleset);
        let (_, ctx) = self.item_birth_context(place.branch, place.depth, place.in_mklev);
        let registry = self.genocide_registry.clone();
        let gone = |d: &MonsterDef| is_genocided(&registry, &d.name.to_lowercase(), d.glyph);
        let def = rndmonst_adj(&rules, &ctx, 0, 0, gone, |n| self.rn2(n))?;
        rules.monsters.iter().position(|d| std::ptr::eq(d, def))
    }
}

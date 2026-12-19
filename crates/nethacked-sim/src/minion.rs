//! Demons and minions (C minion.c): the summoning of a demon's or a
//! minion's kin (`msummon`, `summonmu` of mhitu.c) and of a god's minion
//! (`summon_minion`), a demon's blackmail (`demon_talk`, `bribe`) and the
//! picks of a demon or an Angel (`dprince`, `dlord`, `llord`, `lminion`,
//! `ndemon`).
//!
//! not modelled: the guardian angel of the Astral Plane, lose_guardian_angel
//! and gain_guardian_angel (minion.c:468, 498; M5c)

use nethacked_arena::ActorId;
use nethacked_core::peace::A_NONE;

use crate::world::SimulationWorld;

mod dlords;
mod summon;
mod talk;

/// C `A_LAWFUL` (align.h).
pub(crate) const A_LAWFUL: i8 = 1;
/// C `A_NEUTRAL`.
pub(crate) const A_NEUTRAL: i8 = 0;
/// C `A_CHAOTIC`.
pub(crate) const A_CHAOTIC: i8 = -1;

/// C `sgn(a)` of an alignment other than `A_NONE`.
pub(crate) fn sgn(a: i8) -> i8 {
    a.signum()
}

impl SimulationWorld {
    /// C `mon_aligntyp(mon)`: a minion's god's alignment, else its species';
    /// `A_NONE` stays, the rest are their sign.
    // not modelled: a priest's shrine (EPRI shralign, M5c)
    // C: priest.c mon_aligntyp
    pub(crate) fn mon_aligntyp(&self, mon: ActorId) -> i8 {
        let m = &self.arena.actors[mon];
        let own = m
            .mon
            .emin
            .as_ref()
            .filter(|_| m.mon.isminion)
            .map(|e| e.min_align);
        let algn = own
            .or_else(|| self.mdat(mon).map(|d| d.maligntyp))
            .unwrap_or(0);
        if algn == A_NONE {
            return A_NONE; // negative but differs from chaotic
        }
        sgn(algn)
    }

    /// C `monster_census(spotted)` (minion.c:40): the monsters on the
    /// level, or those the hero sees or senses.
    // C: minion.c monster_census
    pub fn monster_census(&mut self, spotted: bool) -> i32 {
        let mut count = 0;
        for mtmp in self.fmon() {
            if self.deadmonster(mtmp) {
                continue;
            }
            let m = &self.arena.actors[mtmp];
            if m.mon.isgd && m.coord.x == 0 {
                continue;
            }
            if spotted && !self.canspotmon(m) {
                continue;
            }
            count += 1;
        }
        count
    }
}

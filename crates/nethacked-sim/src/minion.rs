//! Demons and minions (C minion.c): the summoning of a demon's or a
//! minion's kin (`msummon`, `summonmu` of mhitu.c) and of a god's minion
//! (`summon_minion`), a demon's blackmail (`demon_talk`, `bribe`) and the
//! picks of a demon or an Angel (`dprince`, `dlord`, `llord`, `lminion`,
//! `ndemon`).
//!
//! not modelled: the guardian angel of the Astral Plane, lose_guardian_angel
//! and gain_guardian_angel (minion.c:468, 498; M6c)

use crate::events::GameEvent;
use nethacked_arena::ActorId;
use nethacked_arena::ActorRecord;
use nethacked_core::peace::A_NONE;

use crate::world::SimulationWorld;

mod dlords;
mod summon;
mod talk;

pub(crate) use talk::scan_long;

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

/// The alignment of a priest's shrine (EPRI) or a minion's god (EMIN); `None` for others.
pub(crate) fn own_align(mon: &ActorRecord) -> Option<i8> {
    let m = &mon.mon;
    if m.ispriest {
        m.epri.as_ref().map(|e| e.shralign)
    } else if m.isminion {
        m.emin.as_ref().map(|e| e.min_align)
    } else {
        None
    }
}

impl SimulationWorld {
    /// C `mon_aligntyp(mon)`: a temple priest's shrine's alignment, a
    /// minion's god's, else its species'; `A_NONE` stays, the rest are their
    /// sign.
    // C: priest.c mon_aligntyp
    pub(crate) fn mon_aligntyp(&self, mon: &ActorRecord) -> i8 {
        let species = || self.ruleset.monster_for_actor(mon).map(|d| d.maligntyp);
        let algn = own_align(mon).or_else(species).unwrap_or(0);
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

impl SimulationWorld {
    /// The guardian angel `mon` abandons the hero; `None` if it was not made yet.
    // not ported: lose_guardian_angel (E1)
    // C: minion.c lose_guardian_angel
    #[allow(dead_code)] // no caller until the port of its C caller
    pub(crate) fn lose_guardian_angel(
        &mut self,
        mon: Option<ActorId>,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("lose_guardian_angel");
        let _ = (mon, events);
    }
}

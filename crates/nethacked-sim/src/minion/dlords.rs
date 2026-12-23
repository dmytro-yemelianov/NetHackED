//! The picks of a demon or an Angel (C minion.c `dprince`, `dlord`,
//! `llord`, `lminion`, `ndemon`): a species number, `None` for C's
//! `NON_PM`.

use nethacked_data::mondata::{is_lord, is_ndemon};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_types::BranchId;

use super::{sgn, A_NONE};
use crate::makemon::ClassPick;
use crate::mkobj::species::Mndx;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `In_endgame(&u.uz)`.
    // not modelled: the elemental planes, which the engine does not build (M6c)
    // C: dungeon.c In_endgame
    pub(crate) fn in_endgame(&self) -> bool {
        self.current_branch == BranchId::ElementalPlanes
    }

    /// One of C's monster numbers `first..=last` by `rn1`, of the alignment
    /// `atyp` and not gone; 20 tries, none in the endgame.
    fn demon_of_rank(&mut self, first: M, last: M, atyp: i8) -> Option<Mndx> {
        let tries = if self.in_endgame() { 0 } else { 20 };
        for _ in 0..tries {
            let range = u32::from(last.0 + 1 - first.0);
            let pm = M(self.rn1(range, i32::from(first.0)) as u16);
            let Some(m) = self.species_index(pm) else {
                continue;
            };
            let align = self.ruleset.monsters[m].maligntyp;
            if !self.is_gone(m) && (atyp == A_NONE || sgn(align) == sgn(atyp)) {
                return Some(m);
            }
        }
        None
    }

    /// C `dprince(atyp)`: a demon prince, else a lord.
    // C: minion.c dprince
    pub(crate) fn dprince(&mut self, atyp: i8) -> Option<Mndx> {
        match self.demon_of_rank(M::ORCUS, M::DEMOGORGON, atyp) {
            Some(m) => Some(m),
            None => self.dlord(atyp), // approximate
        }
    }

    /// C `dlord(atyp)`: a demon lord, else a minor demon.
    // C: minion.c dlord
    pub(crate) fn dlord(&mut self, atyp: i8) -> Option<Mndx> {
        match self.demon_of_rank(M::JUIBLEX, M::YEENOGHU, atyp) {
            Some(m) => Some(m),
            None => self.ndemon(atyp), // approximate
        }
    }

    /// C `llord()`: the Archon, else a lesser Angel.
    // C: minion.c llord
    pub(crate) fn llord(&mut self) -> Option<Mndx> {
        let archon = self.species_index(M::ARCHON);
        match archon.filter(|m| !self.is_gone(*m)) {
            Some(m) => Some(m),
            None => self.lminion(), // approximate
        }
    }

    /// C `lminion()`: an `A` that is no lord, in 20 tries.
    // C: minion.c lminion
    pub(crate) fn lminion(&mut self) -> Option<Mndx> {
        for _ in 0..20 {
            let ptr = self.mkclass('A', ClassPick::default());
            if let Some(m) = ptr.filter(|m| !is_lord(&self.ruleset.monsters[*m])) {
                return Some(m);
            }
        }
        None
    }

    /// C `ndemon(atyp)`: a minor demon of the alignment `atyp` (`A_NONE`:
    /// any), in one try.
    // C: minion.c ndemon
    pub(crate) fn ndemon(&mut self, atyp: i8) -> Option<Mndx> {
        let atyp = (atyp != A_NONE).then_some(atyp);
        let ptr = self.mkclass_aligned('&', ClassPick::default(), atyp);
        ptr.filter(|m| is_ndemon(&self.ruleset.monsters[*m]))
    }
}

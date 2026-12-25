//! The engraving of a square goes, moves or is read (engrave.c).

use nethacked_types::{Coord, COLNO, ROWNO};

use nethacked_core::engraving::{Engraving, EngravingMedium};

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

/// C `engr_can_be_felt(ep)`: fingers tell what is cut or burned into the floor.
// C: engrave.c engr_can_be_felt
pub(crate) fn engr_can_be_felt(ep: &Engraving) -> bool {
    use EngravingMedium as M;
    matches!(ep.medium, M::Carved | M::Headstone | M::Burned)
}

impl SimulationWorld {
    /// C `del_engr(ep)` of the engraving at `at`.
    // C: engrave.c del_engr
    pub(crate) fn del_engr(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        if self.level.remove_engraving(at).is_some() {
            events.push(GameEvent::EngravingDegraded {
                coord: at,
                remaining: None,
            });
        }
    }

    /// C `rloc_engr(ep)`: the engraving at `at` goes to a random place, or
    /// stays when none is found. Where it is then.
    // C: engrave.c rloc_engr
    pub(crate) fn rloc_engr(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> Coord {
        for _ in 0..200 {
            let tx = self.rn1(COLNO as u32 - 3, 2);
            let ty = self.rn2(ROWNO as u32);
            let to = Coord::new_unchecked(tx as usize, ty as usize);
            if self.level.get_engraving(to).is_some() || !self.goodpos(to, None, MmFlags::NONE) {
                continue;
            }
            if let Some(ep) = self.level.remove_engraving(at) {
                events.push(GameEvent::EngravingDegraded {
                    coord: at,
                    remaining: None,
                });
                self.level.set_engraving(to, ep);
            }
            return to;
        }
        at
    }

    /// She has read the engraving at `at`, and knows where it is.
    // C: part of `doengrave` and `engrave` (engrave.c)
    pub(super) fn engraving_is_read(&mut self, at: Coord) {
        if let Some(ep) = self.level.engravings.get_mut(&at) {
            (ep.eread, ep.erevealed) = (true, true);
        }
    }
}

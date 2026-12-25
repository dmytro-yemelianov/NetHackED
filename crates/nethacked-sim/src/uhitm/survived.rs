//! A blow that the hero's target lives through (C `uhitm.c` the end of
//! `known_hitum`): it may flee, take the blow as a miss, or lose part of its
//! tail.

use nethacked_arena::ActorId;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// `known_hitum` after a blow that `mon` lives through: one badly hurt
    /// flees one time in 25 (and lets go of the hero, if it only held her),
    /// a blow that took no hit points was a miss, and a long worm hit is cut
    /// at `at`.
    // C: uhitm.c known_hitum
    pub(super) fn blow_survived(
        &mut self,
        mon: ActorId,
        (at, oldhp): (Coord, u32),
        slice_or_chop: bool,
        mhit: &mut bool,
        events: &mut Vec<GameEvent>,
    ) {
        let flees = self.rn2(25) == 0;
        // one the blow knocked off the level leads those on their way
        let left = self.migrating.first().map(|m| &m.actor);
        let Some(m) = self.arena.actors.get(mon).or(left) else {
            return;
        };
        let (hp, wormno, m_id) = (m.hp, m.mon.wormno, m.mon.m_id);
        if flees && hp < m.max_hp / 2 && !self.engulfing_u(mon) {
            // maybe should regurgitate if swallowed?
            let fleetime = if self.rn2(3) == 0 {
                self.rnd(100) as i32
            } else {
                0
            };
            match self.arena.actors.contains_key(mon) {
                true => self.monflee(mon, fleetime, false, true, events),
                false => self.with_migrant(m_id, |w, mon| {
                    w.monflee(mon, fleetime, false, true, events);
                }),
            }
            let sticky = self.youmonst_data().is_some_and(sticks);
            if self.plight.ustuck == Some(mon) && !self.plight.uswallow && !sticky {
                self.set_ustuck(None);
            }
        }
        // Vorpal Blade hit converted to miss; could be headless monster or
        // worm tail
        if hp == oldhp {
            *mhit = false;
        }
        if wormno != 0 && *mhit {
            self.cutworm(mon, at, slice_or_chop, events);
        }
    }

    /// C `hmon`'s `anger_guards`: the target is a peaceful priest,
    /// shopkeeper or watchman.
    // C: uhitm.c hmon
    pub(crate) fn anger_guards(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon];
        let watch = self
            .mdat(mon)
            .is_some_and(nethacked_data::mondata::is_watch);
        m.is_peaceful && (m.mon.ispriest || m.mon.isshk || watch)
    }

    /// The end of C `hmon`: a priest's god strikes back one time in two,
    /// and a peaceful one hit angers the guards.
    // C: uhitm.c hmon
    pub(crate) fn hmon_after(
        &mut self,
        mon: ActorId,
        anger_guards: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let m = self.arena.actors.get(mon);
        if m.is_some_and(|m| m.mon.ispriest) && self.rn2(2) == 0 {
            self.ghod_hitsu(mon, events);
        }
        if anger_guards {
            let deaf = self.h_or_e(nethacked_data::Prop::Deaf);
            let _ = self.angry_guards(deaf, events);
        }
    }
}

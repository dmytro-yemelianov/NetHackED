//! Healing by magic (C potion.c `healup`).

use super::SICK_ALL;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `healup(nhp, nxtra, curesick, cureblind)`: the hero gains `nhp` hit
    /// points, in the form she has; beyond her maximum it grows by `nxtra`.
    // C: potion.c healup
    pub(crate) fn healup(
        &mut self,
        nhp: i32,
        nxtra: i32,
        curesick: bool,
        cureblind: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if nhp != 0 && self.hero.upolyd() {
            let (mh, mhmax) = self.form_hp();
            if mh + nhp > mhmax {
                self.set_form_hp(mhmax + nxtra, mhmax + nxtra);
            } else {
                self.set_form_hp(mh + nhp, mhmax);
            }
        } else if nhp != 0 {
            let (hp, max) = self.uhp();
            if hp + nhp > max {
                self.set_uhp(max + nxtra, max + nxtra);
                self.plight.uhppeak = self.plight.uhppeak.max(max + nxtra);
            } else {
                self.set_uhp(hp + nhp, max);
            }
        }
        if cureblind {
            // healing magic cleans off mundane dirt too, else blindness
            // isn't cured
            self.plight.ucreamed = 0;
            self.make_blinded(0, true, events);
            self.make_deaf(0, true, events); // heal deafness too
        }
        if curesick {
            self.make_vomiting(0, true, events);
            self.make_sick(0, None, true, SICK_ALL, events);
        }
    }
}

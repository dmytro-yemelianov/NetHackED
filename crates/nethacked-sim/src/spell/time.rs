//! What time does to the hero's spells: she forgets them, and the spell of
//! protection wears off.

use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `age_spells()`, once a turn: her knowledge of every spell fades.
    // C: spell.c age_spells
    pub(crate) fn age_spells(&mut self) {
        for spell in &mut self.spells.spl_book {
            if spell.sp_know != 0 {
                spell.sp_know -= 1;
            }
        }
    }

    /// Dissipates the protection of the spell.
    // C: part of timeout.c nh_timeout (`u.usptime`)
    pub(crate) fn spellprot_dissipates(&mut self, events: &mut Vec<GameEvent>) {
        if self.spells.usptime == 0 {
            return;
        }
        self.spells.usptime -= 1;
        if self.spells.usptime == 0 && self.progress.uspellprot > 0 {
            self.spells.usptime = self.spells.uspmtime;
            self.progress.uspellprot -= 1;
            self.find_ac();
            if !self.blind() {
                let left = self.progress.uspellprot > 0;
                self.norep(events, Messages::haze_dissipates(left, self.locale));
            }
        }
    }
}

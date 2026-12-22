//! The hero's magical energy drained by a monster's attack (C trap.c
//! `drain_en`) or by an anti-magic field.

use crate::events::GameEvent;
use crate::world::SimulationWorld;

use super::say;
use nethacked_i18n::Messages;

impl SimulationWorld {
    /// C `drain_en(n, max_already_drained)`.
    // C: trap.c drain_en
    pub(crate) fn drain_en(
        &mut self,
        mut n: u32,
        max_already_drained: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let mut exclaim = max_already_drained;
        let gone = self.player_max_pw < 1;
        if gone {
            // energy is completely gone
            (self.player_pw, self.player_max_pw) = (0, 0);
        } else {
            // throttle further loss a bit when there's not much left to lose
            if n > (self.player_pw + self.player_max_pw) / 3 {
                n = self.rnd(n);
            }
            exclaim |= n > self.player_pw;
            if n > self.player_pw {
                let loss = self.rnd(n - self.player_pw);
                self.player_max_pw = self.player_max_pw.saturating_sub(loss);
                self.player_pw = 0;
            } else {
                // may be greater than the maximum if the caller reduced it
                self.player_pw = (self.player_pw - n).min(self.player_max_pw);
            }
        }
        say(events, &Messages::energy_drains(gone, exclaim, self.locale));
    }
}

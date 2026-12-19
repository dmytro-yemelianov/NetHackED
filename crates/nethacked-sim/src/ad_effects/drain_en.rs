//! The hero's magical energy drained by a monster's attack (C trap.c
//! `drain_en`, called with `FALSE` by the mhitu branch of `mhitm_ad_dren`).

use crate::events::GameEvent;
use crate::world::SimulationWorld;

use super::say;

impl SimulationWorld {
    /// C `drain_en(n, FALSE)` (trap.c:5200).
    pub(super) fn drain_en(&mut self, mut n: u32, events: &mut Vec<GameEvent>) {
        if self.player_max_pw < 1 {
            self.player_pw = 0;
            self.player_max_pw = 0;
            say(events, "You feel momentarily lethargic.");
            return;
        }
        if n > (self.player_pw + self.player_max_pw) / 3 {
            n = self.rnd(n.max(1));
        }
        let punct = if n > self.player_pw { '!' } else { '.' };
        say(
            events,
            &format!("You feel your magical energy drain away{punct}"),
        );
        if n > self.player_pw {
            let over = n - self.player_pw;
            let loss = self.rnd(over);
            self.player_max_pw = self.player_max_pw.saturating_sub(loss);
            self.player_pw = 0;
        } else {
            self.player_pw -= n;
            self.player_pw = self.player_pw.min(self.player_max_pw);
        }
    }
}

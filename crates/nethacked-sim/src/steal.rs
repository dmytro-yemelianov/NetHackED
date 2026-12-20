//! A thief at work (C steal.c): `steal` and its armor that comes off over
//! turns (`stealarm`, `unstolenarm`), gold (`stealgold`), the Amulet and the
//! quest artifacts (`stealamulet`), a mimic that keeps what pokes it
//! (`maybe_absorb_item`). C's `afternmv == stealarm` is `stealoid` and
//! `stealmid` both set; `unstolenarm` is `stealoid` alone, once `thiefdead`
//! cleared `stealmid`.

mod amulet;
mod arm;
mod gold;
mod take;
mod worn;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `thiefdead()`: the monster that was stealing from the hero died; armor
    /// she is taking off for it stays hers (`afternmv = unstolenarm`).
    // C: steal.c thiefdead
    pub fn thiefdead(&mut self) {
        // hero is busy taking off an item of armor which takes multiple turns
        let stealarm = self.attack.stealoid != 0 && self.attack.stealmid != 0;
        self.attack.stealmid = 0;
        if stealarm {
            // afternmv = unstolenarm: stealoid alone. Not modelled:
            // ga.afternmv as a function; stealarm() and unstolenarm() run
            // from theft_afternmv by stealoid and stealmid (M8)
            self.moveloop.nomovemsg = None;
        }
    }

    /// C `unresponsive()`: a helpless hero who is unconscious, fainted, frozen
    /// or paralyzed cannot be charmed (`Unaware`, and paralysis too).
    // C: steal.c unresponsive
    pub(crate) fn unresponsive(&self) -> bool {
        if !self.hero_helpless() {
            return false;
        }
        let frozen = self
            .multi_reason()
            .is_some_and(|why| why.starts_with("frozen") || why.starts_with("paralyzed"));
        self.unconscious() || self.fainted() || frozen
    }

    /// C `unmul`'s `afternmv` when it is `stealarm` or `unstolenarm`; false
    /// for any other.
    pub(crate) fn theft_afternmv(&mut self, events: &mut Vec<GameEvent>) -> bool {
        match (self.attack.stealoid, self.attack.stealmid) {
            (0, _) => false,
            (_, 0) => {
                self.unstolenarm(events);
                true
            }
            _ => {
                self.stealarm(events);
                true
            }
        }
    }
}

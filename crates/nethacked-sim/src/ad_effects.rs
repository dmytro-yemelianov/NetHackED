//! What is left of the hero-side effects of a landed monster attack: the
//! helpers of blinding, death, energy drain and poison. Every `mhitm_ad_*`
//! handler is ported in `mhitm_ad/`.

use crate::events::GameEvent;
use crate::world::SimulationWorld;

mod blnd;
mod deth;
#[cfg(all(test, feature = "oracle"))]
mod deth_tests;
mod drain_en;
mod poison;

impl SimulationWorld {
    /// C `u_maybe_impaired()` (hack.c:2420): stunned, or confused and `!rn2(5)`.
    pub(crate) fn hero_moves_at_random(&mut self) -> bool {
        let t = &self.hero.afflictions.transient;
        let (stunned, confused) = (t.stunned > 0, t.confused > 0);
        stunned || (confused && self.rn2(5) == 0)
    }
}

fn say(events: &mut Vec<GameEvent>, text: &str) {
    events.push(GameEvent::LogMessage {
        text: text.to_string(),
    });
}

//! What is left of the hero-side effects of a landed monster attack: the
//! stubs of E1 (`mhitm_ad_stck`, `_wrap`) and W1 (`_were`) still say today's
//! line. Every other `mhitm_ad_*` handler is ported in `mhitm_ad/`.

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_i18n::Messages;
use nethacked_types::{Attack, DamageType};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

mod blnd;
mod deth;
mod drain_en;
mod poison;

impl SimulationWorld {
    /// The mhitu branch of the E1 and W1 stubs, until their cards fill them:
    /// the line of the sticking, coiling or fever, and the damage unchanged.
    pub(crate) fn todays_effect(
        &mut self,
        attacker: &ActorRecord,
        magr: ActorId,
        attack: &Attack,
        events: &mut Vec<GameEvent>,
    ) {
        let negated = |w: &mut Self, ev: &mut Vec<GameEvent>| {
            w.mhitm_mgc_atk_negated(magr, w.player_id, false, ev)
        };
        match attack.ad {
            // uhitm.c mhitm_ad_stck
            DamageType::Sticky if !negated(self, events) => {
                let text = Messages::you_stick_to(&self.mon_nam(attacker), self.locale);
                say(events, &text);
            }
            // uhitm.c mhitm_ad_wrap
            DamageType::Wrap if !negated(self, events) => {
                let text = Messages::coils_around_you(&self.mon_nam(attacker), self.locale);
                say(events, &text);
            }
            // uhitm.c mhitm_ad_were
            DamageType::Lycanthropy if self.rn2(2) == 0 && !negated(self, events) => {
                let text = Messages::feverish_from_bite(&self.mon_nam(attacker), self.locale);
                say(events, &text);
            }
            _ => {}
        }
    }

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

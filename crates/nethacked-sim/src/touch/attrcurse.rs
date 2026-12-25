//! C sit.c `attrcurse`: a gremlin's touch at night (or a throne) takes an
//! intrinsic away.

use nethacked_data::props::intrinsic::INTRINSIC;
use nethacked_data::Prop;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// The intrinsics of `attrcurse`'s cases 1 to 11 (sit.c:649-755), each
/// falling through to the next when the hero lacks it.
const CASES: [Prop; 11] = [
    Prop::FireRes,
    Prop::Teleport,
    Prop::PoisonRes,
    Prop::Telepat,
    Prop::ColdRes,
    Prop::Invis,
    Prop::SeeInvis,
    Prop::Fast,
    Prop::Stealth,
    Prop::Protection,
    Prop::AggravateMonster,
];

impl SimulationWorld {
    /// C `attrcurse()` for a caller that drops C's result.
    // C: sit.c attrcurse
    pub fn attrcurse(&mut self, events: &mut Vec<GameEvent>) {
        let _ = self.attrcurse_prop(events);
    }

    /// C `attrcurse()`: from the case of `rnd(11)` on, the first intrinsic
    /// the hero has from outside, her race or her experience is lost with
    /// its line. Returns it, C's `ret` (`None` for 0).
    // C: sit.c attrcurse
    pub(crate) fn attrcurse_prop(&mut self, events: &mut Vec<GameEvent>) -> Option<Prop> {
        let first = self.rnd(11) as usize;
        let case =
            (first..=CASES.len()).find(|&c| self.uprop(CASES[c - 1]).intrinsic & INTRINSIC != 0)?;
        let prop = CASES[case - 1];
        // intrinsic protection is just disabled, not set back to 0
        self.clear_intrinsic(prop, INTRINSIC);
        match prop {
            Prop::Telepat if self.blind() && !self.blind_telepat() => {
                self.see_monsters(events); // can't sense mons anymore!
            }
            Prop::SeeInvis if !self.see_invisible() => {
                // not modelled: set_mimic_blocking and newsym of her own
                // square, the display (M8)
                self.see_monsters(events);
            }
            _ => {}
        }
        let halluc = self.hallucination();
        say(events, Messages::attrcurse_line(case, halluc, self.locale));
        Some(prop)
    }
}

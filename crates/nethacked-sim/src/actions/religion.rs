use nethacked_data::Prop;
use nethacked_i18n::Messages;
use nethacked_types::Alignment;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

mod altar;
mod corpse;
mod crown;
mod fix;
mod forecast;
mod gift;
mod offer;
mod pleased;
mod prayer;
mod trouble;
mod turn;
mod wrath;

pub use forecast::{Chances, PrayerForecast, Verdict};
pub use pleased::{Favor, Mend};
pub use wrath::Wrath;

pub(crate) use pleased::STRIDENT;

impl SimulationWorld {
    /// The hero may hear again after a god has spoken or she fainted.
    /// Chance of deafness going away while she was fainted, or if not then.
    // C: part of Hear_again (eat.c)
    pub(crate) fn hear_again(&mut self, _events: &mut [GameEvent]) {
        if self.rn2(2) == 0 {
            // C clears the deafness here without a word
            self.set_itimeout(Prop::Deaf, 0);
        }
    }

    /// A god of `g_align` says `words`, or a line of C's own.
    // C: pray.c godvoice
    pub(crate) fn godvoice(
        &mut self,
        g_align: Alignment,
        words: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) {
        let god = self.align_gname(Some(g_align));
        let voice = self.rn2(4) as usize; // C ROLL_FROM(godvoices)
        say(events, &Messages::godvoice(&god, voice, words, self.locale));
    }
}

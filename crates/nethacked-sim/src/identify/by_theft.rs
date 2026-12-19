//! What a monster does to the pack (C `sit.c` `rndcurse`): a cursed object is
//! not named at all. A theft is `steal` (steal.rs).

use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The lines of a spell that curses the pack. C does not tell which
    /// objects it takes.
    // C: the lines of `mcast_spell` (mcastu.c) and `rndcurse` (sit.c)
    pub(crate) fn pack_is_cursed(&self, events: &mut Vec<GameEvent>) {
        // not modelled: Magicbane, and how many objects rndcurse takes (M5b)
        for line in Messages::pack_is_cursed(self.locale) {
            say(events, line);
        }
    }
}

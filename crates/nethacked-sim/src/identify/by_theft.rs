//! What a monster does to the pack (C `steal.c` `steal`, `sit.c` `rndcurse`):
//! a stolen object is named by its look, a cursed one not at all.

use nethacked_arena::{ActorRecord, ItemId};
use nethacked_i18n::{mon_nam, Messages};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `steal`'s line for `otmp`, now in the pack of `mtmp`; `named` when the
    /// last line told who took it off.
    // C: steal.c steal
    pub(crate) fn stole(
        &mut self,
        mtmp: &ActorRecord,
        otmp: ItemId,
        named: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let def = self.ruleset.monster_for_actor(mtmp);
        let nymph = def.is_some_and(|def| def.glyph == 'n'); // C S_NYMPH
        let name = self.doname_observe(otmp);
        // not modelled: Some_Monnam, "Someone" for a thief unseen (M5)
        let line = if named && nymph {
            Messages::she_stole(&name, self.locale)
        } else {
            let article = crate::peace::monnam_article(&self.ruleset, &mtmp.name);
            let who = mon_nam(&mtmp.name, article, self.locale);
            Messages::monster_stole(&who, &name, self.locale)
        };
        say(events, &line);
    }

    /// The lines of a spell that curses the pack. C does not tell which
    /// objects it takes.
    // C: the lines of `mcast_spell` (mcastu.c) and `rndcurse` (sit.c)
    pub(crate) fn pack_is_cursed(&self, events: &mut Vec<GameEvent>) {
        // not modelled: Magicbane, and how many objects rndcurse takes (M5)
        for line in Messages::pack_is_cursed(self.locale) {
            say(events, line);
        }
    }
}

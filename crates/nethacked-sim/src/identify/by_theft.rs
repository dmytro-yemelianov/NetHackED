//! What a monster does to the pack (C `steal.c` `steal`, `sit.c` `rndcurse`):
//! a stolen object is named by its look, a cursed one not at all.

use nethacked_arena::{ActorRecord, ItemId};
use nethacked_i18n::monnam::{some_mon_nam, MonsterView};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `attacker` takes off `id` if the hero wears it (steal.c:505-512,
    /// 570-584). Returns how she sees the thief, as `stole` wants it, and
    /// whether C's last line told of it (`PLNMSG_MON_TAKES_OFF_ITEM`).
    // C: part of `steal` (steal.c)
    pub(crate) fn thief_takes_off(
        &mut self,
        attacker: &ActorRecord,
        id: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> (MonsterView, bool) {
        let told = events.len();
        let thief = self.view_of_record(attacker);
        if self.owornmask(id).bits() == 0 {
            return (thief, false);
        }
        self.worn_item_removal(attacker, id, events);
        // her blindfold may be gone (steal.c:566)
        let thief = match thief.spotted {
            true => thief,
            false => self.view_of_record(attacker),
        };
        (thief, events.len() == told + 1)
    }

    /// `steal`'s line for `otmp`, now in the pack of `mtmp`, whom the hero saw
    /// as `thief` before; `named` when the last line told who took it off.
    // C: steal.c steal
    pub(crate) fn stole(
        &mut self,
        (mtmp, thief): (&ActorRecord, &MonsterView),
        otmp: ItemId,
        named: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let def = self.ruleset.monster_for_actor(mtmp);
        let nymph = def.is_some_and(|def| def.glyph == 'n'); // C S_NYMPH
        let name = self.doname_observe(otmp);
        let line = if named && nymph {
            Messages::she_stole(&name, self.locale)
        } else {
            let who = some_mon_nam(thief, self.locale);
            Messages::monster_stole(&who, &name, self.locale)
        };
        say(events, &line);
    }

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

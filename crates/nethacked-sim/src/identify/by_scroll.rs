//! The scroll of identify (C `read.c` `seffect_identify`) and the menu that
//! asks which objects to identify (`invent.c` `menu_identify`).

use nethacked_arena::ItemRecord;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::Buc;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::question::Identifying;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The effect of `sobj`, a scroll of identify the engine has used up.
    // C: read.c seffect_identify
    pub(crate) fn seffect_identify(&mut self, sobj: &ItemRecord, events: &mut Vec<GameEvent>) {
        // seffects, read.c:2200, just for trying; the other scrolls' draw
        // comes with their effects (M7)
        self.exercise(Attr::Wis, true, events);
        // not modelled: the spell of identify, SPE_IDENTIFY (M7)
        let (blessed, cursed) = (sobj.buc == Buc::Blessed, sobj.buc == Buc::Cursed);
        let already_known = self.oc_name_known(K::SCR_IDENTIFY);
        // scroll just identifies itself for any scroll read while confused
        // or for cursed scroll read without knowing identify yet
        let only_itself = self.confusion() || (cursed && !already_known);
        if only_itself || !already_known {
            say(
                events,
                Messages::scroll_of_identify(only_itself, self.locale),
            );
        }
        self.learnscrolltyp(K::SCR_IDENTIFY);
        if only_itself {
            return;
        }
        if self.invent().is_empty() && self.player_gold == 0 {
            say(events, Messages::nothing_else_to_identify(self.locale));
            return;
        }
        let mut cval = 1;
        if blessed || (!cursed && self.rn2(5) == 0) {
            cval = self.rn2(5);
            // note: if cval==0, identify all items
            // not modelled: u.moreluck, a luckstone's part of Luck (M5)
            if cval == 1 && blessed && self.player_luck > 0 {
                cval += 1;
            }
        }
        self.identify_pack(cval as usize, !already_known, events);
    }

    /// Asks which of the unidentified objects to identify, `id_limit` at
    /// most. The answer comes to [`Self::answer_identify`].
    // C: invent.c menu_identify
    pub(super) fn menu_identify(&mut self, id_limit: u32, events: &mut Vec<GameEvent>) {
        self.ask_identify(
            Identifying {
                id_limit,
                next: false,
                tries: 0,
            },
            events,
        );
    }
}

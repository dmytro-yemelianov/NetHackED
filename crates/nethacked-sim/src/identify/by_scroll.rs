//! The scroll of identify (C `read.c` `seffect_identify`) and the menu that
//! asks which objects to identify (`invent.c` `menu_identify`).

use nethacked_arena::ItemRecord;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{Buc, ItemClass};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::question::Identifying;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The effect of `sobj`, a scroll of identify the engine has used up,
    /// or the book of the spell.
    // C: read.c seffect_identify
    pub(crate) fn seffect_identify(&mut self, sobj: &ItemRecord, events: &mut Vec<GameEvent>) {
        // seffects, read.c:2200, just for trying; the other scrolls' draw
        // comes with their effects (M7)
        self.exercise(Attr::Wis, true, events);
        let (blessed, cursed) = (sobj.buc == Buc::Blessed, sobj.buc == Buc::Cursed);
        let is_scroll = sobj.class == ItemClass::Scroll;
        let already_known = !is_scroll || self.oc_name_known(K::SCR_IDENTIFY);
        if is_scroll && self.identify_scroll_only(cursed, already_known, events) {
            return;
        }
        if self.pack_is_empty() {
            let line = match is_scroll {
                true => Messages::nothing_else_to_identify(self.locale),
                false => Messages::nothing_to_identify(self.locale),
            };
            say(events, line);
            return;
        }
        let mut cval = 1;
        if blessed || (!cursed && self.rn2(5) == 0) {
            cval = self.rn2(5);
            // note: if cval==0, identify all items
            // not modelled: u.moreluck, a luckstone's part of Luck (M7)
            if cval == 1 && blessed && self.luck() > 0 {
                cval += 1;
            }
        }
        self.identify_pack(cval as usize, !already_known, events);
    }

    /// The scroll tells what it is; true when that is all it does.
    // C: part of read.c seffect_identify
    fn identify_scroll_only(
        &mut self,
        cursed: bool,
        already_known: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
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
        only_itself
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

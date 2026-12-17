//! The altar (do.c `doaltarobj`; cards K1, D3).

use nethacked_arena::ItemId;
use nethacked_core::conducts::record_altar_action;
use nethacked_i18n::Messages;
use nethacked_types::{Buc, ItemClass};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `id` lands on an altar: the flash of a blessed or a cursed object, or
    /// the line of any other one, shows the hero its blessing. A blind hero
    /// learns nothing.
    // C: do.c doaltarobj
    pub(crate) fn doaltarobj(&mut self, id: ItemId, events: &mut Vec<GameEvent>) {
        if self.blind() {
            return;
        }
        let coin = self.oclass(id) == Some(ItemClass::Coin);
        if coin {
            // coins don't have bless/curse status
            self.arena.items[id].buc = Buc::Uncursed;
        } else {
            // not modelled: an object that lands in a monster's move, which
            // breaks no conduct (M5b)
            record_altar_action(&mut self.conducts);
        }
        let buc = self.arena.items[id].buc;
        let (what, plural) = (self.doname_observe(id), self.is_plural(id));
        if buc == Buc::Uncursed {
            say(
                events,
                &Messages::lands_on_altar(&what, plural, self.locale),
            );
            if !coin {
                self.arena.items[id].obj.bknown = true; // ok to bypass set_bknown()
            }
        } else {
            let blessed = buc == Buc::Blessed;
            let line = Messages::altar_flash(blessed, &what, plural, self.locale);
            say(events, &line);
            if !self.hallucination() {
                self.arena.items[id].obj.bknown = true; // ok to bypass set_bknown()
            }
        }
    }
}

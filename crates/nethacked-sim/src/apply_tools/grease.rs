//! The can of grease (C apply.c `use_grease`).

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::mondata::nohands;
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::Prop;
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::Messages;
use nethacked_types::{Buc, ItemClass};

use crate::events::GameEvent;
use crate::question::{Chosen, Getobj, GetobjOk, ItemsAsk};
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// C `getobj("grease", grease_ok, GETOBJ_PROMPT)`.
const GREASE: Getobj = Getobj {
    word: "grease",
    ok: SimulationWorld::grease_ok,
    gold: GetobjOk::Exclude,
    hands: GetobjOk::Suggest,
    allowcnt: false,
};

impl SimulationWorld {
    /// C `grease_ok(obj)`: `getobj`'s callback for what is greased. What is
    /// covered may be chosen, and is refused then.
    // C: apply.c grease_ok
    pub fn grease_ok(&self, obj: ItemId) -> GetobjOk {
        match self.oclass(obj) {
            Some(ItemClass::Coin) => GetobjOk::Exclude,
            _ if self.is_inaccessible(obj, false) => GetobjOk::ExcludeSelectable,
            _ => GetobjOk::Suggest,
        }
    }

    /// The can slips out of her fingers, or she is asked what to grease. True
    /// when it took the move already.
    // C: apply.c use_grease
    pub(crate) fn use_grease(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if self.glib() {
            self.can_slips(obj, events);
        } else if self.arena.items[obj].enchantment > 0 {
            let clumsy = self.arena.items[obj].buc == Buc::Cursed || self.h_or_e(Prop::Fumbling);
            if !(clumsy && self.rn2(2) == 0) {
                let prompt = self.getobj_question(&GREASE);
                self.ask_items(ItemsAsk::GreaseWhat { can: obj }, prompt, Vec::new());
                return false;
            }
            self.consume_obj_charge(obj, true, events);
            self.can_slips(obj, events);
        } else {
            let known = self.arena.items[obj].obj.known;
            let verb = if known { "are" } else { "seem" };
            let who = self.tobjnam_observe(obj, Some(verb));
            say(events, &Messages::can_is_empty(&who, known, self.locale));
        }
        true
    }

    /// "The can of grease slips from your fingers."
    // C: part of `use_grease` (apply.c)
    fn can_slips(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let who = self.tobjnam_observe(obj, None);
        let plural = self.is_plural(obj);
        // C fingers_or_gloves(FALSE)
        let fingers = makeplural(self.body_part(self.player_id, Part::Finger));
        say(
            events,
            &Messages::slips_from_your(&who, plural, &fingers, self.locale),
        );
        self.dropx(obj, events);
    }

    /// The answer to "What do you want to grease?"; `false`: C asks again.
    // C: apply.c use_grease
    pub(crate) fn grease_picked(
        &mut self,
        can: ItemId,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let took = match self.getobj_answer(&GREASE, reply, events) {
            Chosen::Again => return false,
            Chosen::Gold | Chosen::Nothing => false,
            Chosen::Object(otmp) if self.inaccessible_equipment(Some(otmp), "grease", events) => {
                false
            }
            Chosen::Object(otmp) => {
                self.grease_it(can, Some(otmp), events);
                true
            }
            Chosen::Hands => {
                self.grease_it(can, None, events);
                true
            }
        };
        self.applied(can, took, events);
        true
    }

    /// A charge goes onto `otmp`, or onto her fingers.
    // C: part of `use_grease` (apply.c)
    fn grease_it(&mut self, can: ItemId, otmp: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        self.consume_obj_charge(can, true, events);
        let oldglib = (self.uprop(Prop::Glib).intrinsic & TIMEOUT) as i32;
        let Some(otmp) = otmp else {
            let more = self.rn1(11, 5); // + 5..15
            self.make_glib(oldglib + more, events);
            let fingers = self.fingers_or_gloves();
            return say(events, &Messages::you_coat_with_grease(&fingers, loc));
        };
        let what = self.yname_observe(otmp);
        say(events, &Messages::you_grease(&what, loc));
        self.arena.items[otmp].obj.greased = true;
        let cursed = self.arena.items[can].buc == Buc::Cursed;
        if cursed && !self.youmonst_data().is_some_and(nohands) {
            let more = self.rn1(6, 10); // + 10..15
            self.make_glib(oldglib + more, events);
            let fingers = self.fingers_or_gloves();
            say(events, &Messages::grease_all_over(&fingers, loc));
        }
    }
}

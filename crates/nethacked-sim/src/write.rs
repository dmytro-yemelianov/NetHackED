//! Writing a scroll or a spellbook with a magic marker (C write.c): the paper
//! is asked for, then what to write on it.

mod work;

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::mondata::nohands;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{MarkerLine, Messages, Paper};
use nethacked_types::ItemClass;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::question::{Chosen, Getobj, GetobjOk, MagicAsk};
use crate::world::{say, SimulationWorld};

/// "write on".
const WRITE_ON: Getobj = Getobj {
    word: "write on",
    ok: SimulationWorld::write_ok,
    gold: GetobjOk::Exclude,
    hands: GetobjOk::Exclude,
    allowcnt: false,
};

/// Ink that writing a scroll takes.
// C: write.c cost
fn scroll_cost(otyp: Option<K>) -> i32 {
    match otyp {
        Some(K::SCR_MAIL) => 2,
        Some(
            K::SCR_LIGHT
            | K::SCR_GOLD_DETECTION
            | K::SCR_FOOD_DETECTION
            | K::SCR_MAGIC_MAPPING
            | K::SCR_AMNESIA
            | K::SCR_FIRE
            | K::SCR_EARTH,
        ) => 8,
        Some(K::SCR_DESTROY_ARMOR | K::SCR_CREATE_MONSTER | K::SCR_PUNISHMENT) => 10,
        Some(K::SCR_CONFUSE_MONSTER) => 12,
        Some(K::SCR_IDENTIFY) => 14,
        Some(
            K::SCR_ENCHANT_ARMOR | K::SCR_REMOVE_CURSE | K::SCR_ENCHANT_WEAPON | K::SCR_CHARGING,
        ) => 16,
        Some(
            K::SCR_SCARE_MONSTER | K::SCR_STINKING_CLOUD | K::SCR_TAMING | K::SCR_TELEPORTATION,
        ) => 20,
        Some(K::SCR_GENOCIDE) => 30,
        _ => 1000, // impossible: such a weird scroll
    }
}

impl SimulationWorld {
    /// C `write_ok(obj)`: `getobj`'s callback for what she writes on.
    // C: write.c write_ok
    pub fn write_ok(&self, obj: ItemId) -> GetobjOk {
        match (self.oclass(obj), self.otyp(obj)) {
            (Some(ItemClass::Scroll | ItemClass::Spellbook), Some(k)) => match k {
                K::SCR_BLANK_PAPER | K::SPE_BLANK_PAPER => GetobjOk::Suggest,
                _ => GetobjOk::Downplay,
            },
            _ => GetobjOk::Exclude,
        }
    }

    /// C `cost(otmp)`: the ink the scroll or book `otyp` takes.
    // C: write.c cost
    fn write_cost(&self, otyp: K) -> i32 {
        let row = nethacked_data::objclass(otyp.obj_index());
        match row.class {
            ItemClass::Spellbook => 10 * i32::from(row.level),
            _ => scroll_cost(Some(otyp)),
        }
    }

    /// Applying the magic marker `pen`: whether it takes the move already.
    /// The answers to its two questions do the rest.
    // C: write.c dowrite
    pub(crate) fn dowrite(&mut self, pen: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        if self.youmonst_data().is_some_and(nohands) {
            say(events, MarkerLine::NeedHands.text(loc));
            return false;
        }
        if self.glib() {
            let who = self.tobjnam_observe(pen, None);
            let fingers = self.fingers_or_gloves();
            let plural = self.is_plural(pen);
            say(
                events,
                &Messages::slips_from_your(&who, plural, &fingers, loc),
            );
            self.dropx(pen, events);
            return true;
        }
        // get paper to write on
        let mut pack = self.invent().into_iter();
        if !pack.any(|o| self.write_ok(o) != GetobjOk::Exclude) {
            say(events, &Messages::nothing_to(WRITE_ON.word, loc));
            return false;
        }
        let prompt = self.getobj_question(&WRITE_ON);
        let paper = ItemId::default();
        self.ask_magic(MagicAsk::WriteWhat { pen, paper }, prompt, Vec::new());
        false
    }

    /// An answer to `dowrite`: the paper, while there is none, then what to
    /// write on it. Whether the command takes the move.
    // C: write.c dowrite
    pub(crate) fn answer_write(
        &mut self,
        (pen, paper): (ItemId, ItemId),
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if paper != ItemId::default() {
            let Reply::Text(text) = reply else {
                return true; // the marker is out already
            };
            return self.write_on(pen, paper, text, events);
        }
        match self.getobj_answer(&WRITE_ON, reply, events) {
            Chosen::Again => {
                let prompt = self.getobj_question(&WRITE_ON);
                self.ask_magic(MagicAsk::WriteWhat { pen, paper }, prompt, Vec::new());
                false
            }
            Chosen::Object(paper) => self.write_paper(pen, paper, events),
            Chosen::Hands | Chosen::Gold | Chosen::Nothing => false,
        }
    }

    /// Whether `paper` is blank, as far as she sees; then what to write.
    // C: write.c dowrite
    fn write_paper(&mut self, pen: ItemId, paper: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        let word = self.paper_word(paper);
        if self.blind() {
            if !self.dknown(paper) {
                say(events, &Messages::dont_know_if_blank(word, loc));
                return false;
            } else if self.oclass(paper) == Some(ItemClass::Spellbook) {
                // can't write a magic book while blind
                let pen = self.ysimple_name(pen);
                say(events, &Messages::no_braille(&pen, loc));
                return false;
            }
        }
        self.observe_object(paper);
        let blank = matches!(
            self.otyp(paper),
            Some(K::SCR_BLANK_PAPER | K::SPE_BLANK_PAPER)
        );
        if !blank {
            say(events, &Messages::not_blank(word, loc));
            self.exercise(Attr::Wis, false, events);
            return true;
        }
        self.makeknown(K::SCR_BLANK_PAPER);
        let prompt = Messages::write_what(word == Paper::Spellbook, loc);
        self.ask_magic(MagicAsk::WriteWhat { pen, paper }, prompt, Vec::new());
        false
    }

    /// C `typeword`: a novel is no spellbook until it is blanked.
    // C: part of `dowrite` (write.c)
    fn paper_word(&self, paper: ItemId) -> Paper {
        match (self.otyp(paper), self.oclass(paper)) {
            (Some(K::SPE_NOVEL), _) => Paper::Novel,
            (_, Some(ItemClass::Spellbook)) => Paper::Spellbook,
            _ => Paper::Scroll,
        }
    }
}

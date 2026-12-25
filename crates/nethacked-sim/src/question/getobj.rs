//! C `getobj` where the engine asks in the middle of a command: the prompt
//! with the letters of what fits, and the letter that answers it.

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::untrap::GetobjOk;
use crate::world::{say, SimulationWorld};

/// One caller's `getobj(word, obj_ok, ctrlflags)`, with `GETOBJ_PROMPT`.
pub(crate) struct Getobj {
    pub word: &'static str,
    /// The callback.
    pub ok: fn(&SimulationWorld, ItemId) -> GetobjOk,
    /// What the callback says of coins, which are in no slot here.
    pub gold: GetobjOk,
    /// What it says of `-`, C's null object.
    pub hands: GetobjOk,
    /// `GETOBJ_ALLOWCNT`.
    pub allowcnt: bool,
}

/// What the letter came to.
pub(crate) enum Chosen {
    Object(ItemId),
    Gold,
    /// `-`, C's `hands_obj`.
    Hands,
    /// Nothing: C returns a null object.
    Nothing,
    /// C asks again.
    Again,
}

impl SimulationWorld {
    /// "What do you want to charge? [b-d or ?*]".
    // C: invent.c getobj
    pub(crate) fn getobj_question(&self, q: &Getobj) -> String {
        let mut pack = self.invent();
        pack.retain(|&o| (q.ok)(self, o) == GetobjOk::Suggest);
        // C's gold is the first of the pack
        let gold = q.gold == GetobjOk::Suggest && self.player_gold > 0;
        let letters: Vec<char> = (gold.then_some('$').into_iter())
            .chain(pack.iter().map(|&o| self.inv_letter(o)))
            .collect();
        let letters = match letters.len() {
            0..=5 => letters.iter().collect(),
            _ => crate::compactify(&letters),
        };
        let letters = match (q.hands, letters.is_empty()) {
            (GetobjOk::Suggest, true) => "-".into(),
            (GetobjOk::Suggest, false) => format!("- {letters}"),
            _ => letters,
        };
        Messages::getobj_prompt(q.word, &letters, self.locale)
    }

    /// The answer: a letter of the pack, with a count before it where the
    /// caller takes one; the part of a stack counted off is what is chosen.
    // not modelled: `?` and `*`, the lists of getobj, which each client
    // shows by itself (M8)
    // C: invent.c getobj
    pub(crate) fn getobj_answer(
        &mut self,
        q: &Getobj,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) -> Chosen {
        let loc = self.locale;
        let text = match reply {
            Reply::Text(text) => text.trim(),
            _ => "",
        };
        let ilet = text.trim_start_matches(|c: char| c.is_ascii_digit());
        let digits = &text[..text.len() - ilet.len()];
        if !digits.is_empty() && !q.allowcnt {
            say(events, Messages::no_count_allowed(loc));
            return Chosen::Again;
        }
        // C get_count stops at LARGEST_INT; no digits, or 0, is no count
        let cnt = match digits {
            "" => 0,
            _ => digits.parse::<u32>().unwrap_or(u32::MAX),
        };
        let Some(ilet) = ilet.chars().next().filter(|k| *k != '\u{1b}') else {
            say(events, Messages::never_mind(loc));
            return Chosen::Nothing;
        };
        if ilet == '-' {
            return self.hands_answer(q, events);
        }
        let gold = ilet == '$' && self.player_gold > 0;
        if gold && q.gold == GetobjOk::Exclude {
            say(events, &Messages::cannot_verb_gold(q.word, loc));
            return Chosen::Nothing;
        }
        let mut pack = self.invent().into_iter();
        let otmp = pack.find(|o| !gold && self.inv_letter(*o) == ilet);
        if otmp.is_none() && !gold {
            say(events, Messages::no_such_object(loc));
            return Chosen::Again;
        }
        let quan = otmp.map_or(self.player_gold, |o| self.arena.items[o].quantity);
        if quan < cnt {
            say(events, &Messages::not_that_many(quan, loc));
            return Chosen::Again;
        }
        let Some(otmp) = otmp else {
            return Chosen::Gold;
        };
        if (q.ok)(self, otmp) == GetobjOk::Exclude {
            let line = self.silly_thing(q.word, otmp);
            say(events, &line);
            return Chosen::Nothing;
        }
        match cnt != 0 && cnt != quan && self.splittable(otmp) {
            true => Chosen::Object(self.splitobj(otmp, cnt)),
            false => Chosen::Object(otmp),
        }
    }

    /// `-`: her hands, where the caller takes them, else a mime.
    // C: part of `getobj` (invent.c)
    fn hands_answer(&self, q: &Getobj, events: &mut Vec<GameEvent>) -> Chosen {
        if q.hands != GetobjOk::Exclude {
            return Chosen::Hands;
        }
        say(events, &Messages::mime(q.word, self.locale)); // mime_action
        Chosen::Nothing
    }
}

//! Artifacts that speak (C artifact.c).

use nethacked_arena::ItemId;
use nethacked_data::artifacts::SPFX_SPEAK;
use nethacked_i18n::Messages;
use nethacked_types::Buc;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `arti_speak(obj)`: a speaking artifact whispers a rumor, true if it
    /// is blessed and false if it is cursed. Whether it did, which takes time.
    // C: artifact.c arti_speak
    pub(crate) fn arti_speak(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if self.arti(obj).is_none_or(|a| a.spfx & SPFX_SPEAK == 0) {
            return false; // nothing happened
        }
        let bcsign = match self.arena.items[obj].buc {
            Buc::Blessed => 1,
            Buc::Uncursed => 0,
            Buc::Cursed => -1,
        };
        let line = match self.getrumor(bcsign, true) {
            "" => Messages::rumors_closed(self.locale),
            line => line,
        };
        let who = self.tobjnam_observe(obj, Some(Messages::whisper_verb(self.locale)));
        say(events, &format!("{who}:"));
        say(events, &Messages::verbalize(line, self.locale));
        true
    }

    /// The end of `doapply`: the tool `obj` speaks. Whether time passes, which
    /// it does if the tool `took` some; a question that waits puts both off.
    // C: apply.c doapply
    pub(crate) fn applied(&mut self, obj: ItemId, took: bool, events: &mut Vec<GameEvent>) -> bool {
        let speaks = self.pending.is_none() && self.arena.items.contains_key(obj);
        (speaks && self.arti_speak(obj, events)) || took
    }
}

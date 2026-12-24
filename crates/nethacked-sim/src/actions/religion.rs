use nethacked_data::Prop;
use nethacked_i18n::Messages;
use nethacked_types::{Alignment, Buc, Tile};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

mod crown;
mod fix;
mod offer;
mod pleased;
mod prayer;
mod trouble;

pub(crate) use pleased::STRIDENT;

impl SimulationWorld {
    /// The artifact a god gives: its base type through `mksobj(otyp, TRUE,
    /// FALSE)` (artifact.c `mk_artifact`), its name and history, and then it
    /// lies at the hero's feet. Not modelled (M7): whether there is a gift and
    /// which one, the count of gifts, the prayer timeout, wisdom, and the
    /// weapon skill that a gift opens.
    // part of C `bestow_artifact` (pray.c)
    fn bestow_gift(&mut self, artifact_name: &str, events: &mut Vec<GameEvent>) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let kind = rules.item(artifact_name).and_then(|def| def.id);
        let Some(art) = rules.artifacts.iter().find(|a| Some(a.item) == kind) else {
            return;
        };
        let id = self.mksobj(art.base, true, false);
        let (item, history) = (&mut self.arena.items[id], &mut self.arena.artifact_history);
        rules.christen_artifact(item, art, history);
        item.enchantment = item.enchantment.max(0);
        item.proofed = true;
        if item.buc == Buc::Cursed {
            self.uncurse(id);
        }
        self.set_own_weight(id);
        let named = self.bare_artifactname_observe(id);
        let simple = (!self.hallucination()).then(|| self.ansimpleoname(id));
        let what = Messages::divine_gift(simple.as_deref(), &named, self.locale);
        self.at_your_feet(&what, events);
        self.dropy(id, events);
        let words = Messages::use_my_gift_wisely(self.locale);
        self.godvoice(self.hero_alignment(), Some(words), events);
        // a hero who sees learns the object and its type
        if !self.hallucination() && !self.blind() {
            self.observe_object(id);
            self.makeknown(art.base);
        }
    }

    /// The altar at `at` is `new_align`'s, and a shrine if it was one.
    // not modelled: the rest of offer_different_alignment_altar (M7)
    // part of C `offer_different_alignment_altar` (pray.c)
    fn convert_altar(&mut self, at: nethacked_types::Coord, new_align: Alignment) {
        if let Tile::Altar { align, .. } = self.level.get_tile_mut(at) {
            *align = new_align;
        }
    }

    /// The hero may hear again after a god has spoken or she fainted.
    /// Chance of deafness going away while she was fainted, or if not then.
    // C: part of Hear_again (eat.c)
    pub(crate) fn hear_again(&mut self, _events: &mut [GameEvent]) {
        if self.rn2(2) == 0 {
            // C clears the deafness here without a word
            self.set_itimeout(Prop::Deaf, 0);
        }
    }

    /// A god of `g_align` says `words`, or a line of C's own.
    // C: pray.c godvoice
    pub(crate) fn godvoice(
        &mut self,
        g_align: Alignment,
        words: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) {
        let god = self.align_gname(Some(g_align));
        let voice = self.rn2(4) as usize; // C ROLL_FROM(godvoices)
        say(events, &Messages::godvoice(&god, voice, words, self.locale));
    }
}

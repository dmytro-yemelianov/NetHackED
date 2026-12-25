//! The monsters that a scroll sends: the cursed scroll of genocide (C read.c
//! `do_genocide`).

use crate::mvitals::G_EXTINCT;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `do_genocide(0)` of C after its question: a cursed scroll sends in four
    /// to six of `species`, each with its company.
    // not modelled: the question itself, and what a hallucinating hero reads
    // in place of the name (M7)
    // C: part of do_genocide (read.c)
    pub(crate) fn reverse_genocide(&mut self, species: Mndx, events: &mut Vec<GameEvent>) {
        let census = self.fmon().len();
        let def = &self.ruleset.monsters[species];
        let (id, name) = (def.id, def.name.clone());
        let unique = def.gen_flags.iter().any(|f| f == "uniq");
        let mut came = false;
        if !unique && !self.is_gone(species) {
            for _ in 0..self.rn1(3, 4) {
                let here = Some(self.hero_coord());
                let flags = MmFlags::NO_MINVENT | MmFlags::NOMSG;
                if self.makemon(Some(species), here, flags, events).is_none() {
                    break;
                }
                came = true;
                if id.is_some_and(|id| self.mvflags(id) & G_EXTINCT != 0) {
                    break; // just made the last one
                }
            }
        }
        if came {
            let several = self.fmon().len() - census > 1;
            say(events, &Messages::sent_in(&name, several, self.locale));
        } else {
            say(events, Messages::nothing_happens(self.locale));
        }
    }
}

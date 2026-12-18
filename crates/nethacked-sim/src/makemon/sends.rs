//! The monsters that a spell or a scroll sends: the cursed scroll of genocide
//! (C read.c `do_genocide`) and the engine's spell of summoning.

use nethacked_arena::ActorRecord;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::world::{say, SimulationWorld};

/// The most monsters of a level that still lets a caster summon.
const CROWDED: usize = 30;

impl SimulationWorld {
    /// C `do_genocide(0)` after its question: a cursed scroll sends in four
    /// to six of `species`, each with its company.
    // not modelled: the question itself, and what a hallucinating hero reads
    // in place of the name (M7)
    // C: read.c do_genocide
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
                if id.is_some_and(|id| self.extinct.contains(&id)) {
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

    /// The summoning half of [`Self::cast_monster_spell`]: up to two
    /// skeletons on the free squares around the caster.
    // not modelled: C mcastu.c `mcast_summon_mons`, what a caster really sends
    pub(crate) fn summon_skeletons(
        &mut self,
        caster: &ActorRecord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(skeleton) = self.species_index(M::SKELETON) else {
            return false;
        };
        let wanted = nethacked_core::calculate_summon_count(self.fmon().len(), CROWDED, 2);
        let mut sent = 0;
        for c in caster.coord.neighbors() {
            if sent < wanted && self.level.is_passable(c) && self.actor_at(c).is_none() {
                let made = self.makemon(Some(skeleton), Some(c), MmFlags::NOMSG, events);
                sent += usize::from(made.is_some());
            }
        }
        if sent > 0 {
            let line = Messages::monster_summon_incantation(&caster.name, sent, self.locale);
            say(events, &line);
        }
        sent > 0
    }
}

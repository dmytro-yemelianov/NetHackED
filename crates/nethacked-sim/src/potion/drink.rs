//! Drinking a potion (C `dodrink`): who may live in the bottle, then the
//! potion itself.

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::{Messages, QuaffLine};
use nethacked_types::ItemClass;

use crate::events::GameEvent;

use crate::helpless::{MultiReason, NoMoveMsg};
use crate::mon_types::MmFlags;
use crate::question::WishGiver;
use crate::world::{say, SimulationWorld};

/// C `POTION_OCCUPANT_CHANCE(n)`: one in this many has an occupant, `n` born.
// C: hack.h POTION_OCCUPANT_CHANCE
fn potion_occupant_chance(born: u8) -> u32 {
    13 + 2 * u32::from(born)
}

impl SimulationWorld {
    /// The hero drinks the potion `idx` of her pack.
    // C: potion.c dodrink
    pub(crate) fn dodrink(&mut self, idx: usize, events: &mut Vec<GameEvent>) {
        let Some(&otmp) = self.invent().get(idx) else {
            return say(events, Messages::no_such_object(self.locale));
        };
        if self.strangled() {
            return say(
                events,
                nethacked_i18n::SinkLine::CantDrink.text(self.locale),
            );
        }
        if self.oclass(otmp) != Some(ItemClass::Potion) {
            let text = self.silly_thing("drink", otmp);
            return say(events, &text);
        }
        if self.bottle_occupied(otmp, "milky", M::GHOST) {
            self.ghost_from_bottle(events);
            self.useup(otmp);
        } else if self.bottle_occupied(otmp, "smoky", M::DJINNI) {
            self.djinni_from_bottle(otmp, WishGiver::Other, events);
            self.useup(otmp);
            if self.wish_is_asked() {
                return; // the wish spends the move
            }
        } else {
            // C uses it up at the end, also when she dies of it (`in_use`)
            let drunk = self.arena.items[otmp].clone();
            self.useup(otmp);
            self.dopotion(&drunk, false, events);
        }
        self.scheduler.hero_act(NORMAL_SPEED);
    }

    /// A potion of the look `descr` may hold a monster `who`, the rarer the
    /// more were born.
    // C: part of `dodrink` (potion.c)
    fn bottle_occupied(&mut self, otmp: ItemId, descr: &str, who: M) -> bool {
        if !self.objdescr_is(otmp, descr) || self.species_gone(who) {
            return false;
        }
        let born = self.births.get(&who).copied().unwrap_or(0);
        self.rn2(potion_occupant_chance(born)) == 0
    }

    /// A ghost comes out of the bottle, and the hero cannot move for fright.
    // not modelled: rndmonnam of a hallucinating hero (display RNG, M8);
    // flags.verbose off (M8)
    // C: potion.c ghost_from_bottle
    pub(crate) fn ghost_from_bottle(&mut self, events: &mut Vec<GameEvent>) {
        let (here, species) = (self.hero_coord(), self.species_index(M::GHOST));
        let ghost = species.and_then(|m| self.makemon(Some(m), Some(here), MmFlags::NOMSG, events));
        let line = match (ghost, self.blind()) {
            (None, _) => QuaffLine::BottleEmpty,
            (_, true) => QuaffLine::SomethingEmerges,
            (_, false) => QuaffLine::GhostEmerges,
        };
        say(events, line.text(self.locale));
        if line == QuaffLine::GhostEmerges {
            say(events, Messages::frightened_unable_to_move(self.locale));
            self.nomul_wake(3, false);
            self.moveloop.multi_reason = Some(MultiReason::BeingFrightened);
            self.moveloop.nomovemsg = Some(NoMoveMsg::RegainComposure);
        }
    }
}

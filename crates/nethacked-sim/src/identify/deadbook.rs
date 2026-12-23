//! The Book of the Dead (C `spell.c` `deadbook`): the ritual, and the dead it raises.

use nethacked_arena::ItemId;
use nethacked_core::{is_candelabrum_ready, is_sanctum_accessible, step_ritual, InvocationStep};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm};
use nethacked_i18n::Messages;
use nethacked_types::Buc;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The Book of the Dead is opened: `study_book`'s and `learn`'s lines for
    /// it and the start of `deadbook`, after which the hero knows it.
    // C: part of `deadbook` (spell.c)
    fn deadbook_opens(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        say(events, Messages::you_begin_the_runes(true, self.locale));
        self.exercise(Attr::Wis, true, events); // you're studying
        say(events, Messages::you_turn_the_dead_pages(self.locale));
        self.makeknown(K::SPE_BOOK_OF_THE_DEAD);
        self.observe_object(book); // in case blind now and hasn't been seen yet
        self.set_known(book); // to avoid "_a_ Book of the Dead"
    }

    /// C `deadbook(book2)`: the last step of the invocation, or the dead rise.
    // not modelled: at the vibrating square C's lines for a cursed book, a relic that is
    // missing or cursed; elsewhere what a blessed book and an uncursed one do (M7)
    // C: spell.c deadbook
    pub(crate) fn deadbook(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        self.deadbook_opens(book, events);
        let here = self.hero_coord();
        let on_vs = self.invocation_pos(here) && self.stairway_at(here).is_none();
        let cursed = self.arena.items[book].buc == Buc::Cursed;
        if !on_vs && cursed {
            self.raise_dead(events);
            return;
        }
        self.ritual_progress = step_ritual(
            self.ritual_progress,
            InvocationStep::ReadBook,
            on_vs,
            &self.candelabrum_state(),
        );
        if is_sanctum_accessible(self.ritual_progress) {
            say(events, "The cavern trembles violently! A subterranean portal to Moloch's Sanctum opens before you!");
        } else if !on_vs {
            say(events, "You recite the eldritch litany of the Book of the Dead, but nothing happens. You are not on the Vibrating Square!");
        } else if !cursed && self.relics_amiss() {
            say(events, Messages::something_is_amiss(self.locale));
            self.raise_dead(events);
        } else {
            say(
                events,
                "You read from the Book of the Dead, but the ritual sequence is incomplete.",
            );
        }
    }

    /// `deadbook`'s case of a relic not prepared properly: she has both, neither that is
    /// prepared is cursed, and one is not prepared.
    // C: spell.c deadbook
    fn relics_amiss(&self) -> bool {
        let has = |k: K| self.m_carrying(self.player_id, k).is_some();
        if !has(K::BELL_OF_OPENING) || !has(K::CANDELABRUM_OF_INVOCATION) {
            return false;
        }
        let (mut arti1_primed, mut arti2_primed, mut arti_cursed) = (false, false, false);
        for otmp in self.invent() {
            let item = &self.arena.items[otmp];
            let primed = match self.otyp(otmp) {
                Some(K::CANDELABRUM_OF_INVOCATION)
                    if is_candelabrum_ready(&self.candelabrum_state()) =>
                {
                    &mut arti1_primed
                }
                // you rang it recently
                Some(K::BELL_OF_OPENING) if self.scheduler.turn as i64 - item.obj.age < 5 => {
                    &mut arti2_primed
                }
                _ => continue,
            };
            match item.buc {
                Buc::Cursed => arti_cursed = true,
                _ => *primed = true,
            }
        }
        !(arti_cursed || arti1_primed && arti2_primed)
    }

    /// `deadbook`'s `raise_dead`: a swarm of undead around her, at times with a dangerous
    /// adversary.
    // C: spell.c deadbook
    fn raise_dead(&mut self, events: &mut Vec<GameEvent>) {
        say(events, Messages::you_raised_the_dead(self.locale));
        let here = self.hero_coord();
        // first maybe place a dangerous adversary
        if self.rn2(3) == 0 {
            let mtmp = [Pm::MASTER_LICH, Pm::NALFESHNEE]
                .into_iter()
                .find_map(|pm| {
                    let ptr = self.species_index(pm);
                    self.makemon(ptr, Some(here), MmFlags::NO_MINVENT, events)
                });
            if let Some(mtmp) = mtmp {
                self.make_hostile(mtmp);
            }
        }
        // not modelled: unturn_dead of what she carries (M7)
        // last place some monsters around you
        self.mkundead(here, true, MmFlags::NO_MINVENT, events);
    }
}

impl SimulationWorld {
    /// The ground round the hero opens and the stairs down appear.
    // not ported: mkinvokearea (R1)
    // C: mklev.c mkinvokearea
    #[allow(dead_code)] // no caller until the port of its C caller
    pub(crate) fn mkinvokearea(&mut self, events: &mut Vec<GameEvent>) {
        self.entered_stub("mkinvokearea");
        let _ = events;
    }
}

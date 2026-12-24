//! The Book of the Dead (C `spell.c` `deadbook`): the ritual, and the dead it raises.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::is_undead;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm};
use nethacked_i18n::Messages;
use nethacked_types::Buc;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::peace::alignment_type;
use crate::props::effects::dist2;
use crate::trap::parts::Part;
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

    /// `confused_book(spellbook)` of C for this book, which is never torn.
    // not modelled: "the next line" of `svc.context.spbook.book`, a book she has begun (M7)
    // C: part of confused_book (spell.c)
    fn confused_book_of_the_dead(&mut self, events: &mut Vec<GameEvent>) {
        self.rn2(3); // C draws before it asks which book it is
        say(events, Messages::reading_the_first_line(self.locale));
    }

    /// C `deadbook(book2)`: the last step of the invocation on the vibrating
    /// square; elsewhere the dead rise, or are calmed.
    // C: spell.c deadbook
    pub(crate) fn deadbook(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        if self.confusion() {
            self.confused_book_of_the_dead(events);
            return;
        }
        self.deadbook_opens(book, events);
        let (here, buc) = (self.hero_coord(), self.arena.items[book].buc);
        if self.invocation_pos(here) && !self.on_stairs(here) {
            if buc == Buc::Cursed {
                say(events, Messages::book_refuses(self.blind(), self.locale));
            } else if self.has_both_relics(events) {
                self.invokes(events);
            }
            return;
        }
        // when not an invocation situation
        match buc {
            Buc::Cursed => self.raise_dead(events),
            Buc::Blessed => {
                for mtmp in self.fmon() {
                    if !self.deadmonster(mtmp) {
                        self.deadbook_pacify_undead(mtmp, events);
                    }
                }
            }
            Buc::Uncursed => {
                let n = self.rn2(3);
                say(events, Messages::uncursed_book_says(n, self.locale));
            }
        }
    }

    /// `deadbook`'s look for the Bell and the Candelabrum in the pack, and
    /// what she is told of the one that is missing.
    // C: part of `deadbook` (spell.c)
    fn has_both_relics(&self, events: &mut Vec<GameEvent>) -> bool {
        let has = |k: K| self.m_carrying(self.player_id, k).is_some();
        let bell = has(K::BELL_OF_OPENING);
        let menorah = has(K::CANDELABRUM_OF_INVOCATION);
        if bell && menorah {
            return true;
        }
        let spine = self.body_part(self.player_id, Part::Spine);
        say(events, &Messages::chill_runs_down(spine, self.locale));
        if !bell {
            if let Some(you) = self.you_hear() {
                say(events, &Messages::faint_chime(you, self.locale));
            }
        }
        if !menorah {
            say(events, Messages::doppelganger_is_amused(self.locale));
        }
        false
    }

    /// `deadbook` with both relics: the way down opens if both are prepared
    /// and neither of them is cursed.
    // not modelled: record_achievement(ACH_INVK) (M8)
    // C: part of `deadbook` (spell.c)
    fn invokes(&mut self, events: &mut Vec<GameEvent>) {
        let (mut arti1_primed, mut arti2_primed, mut arti_cursed) = (false, false, false);
        for otmp in self.invent() {
            let item = &self.arena.items[otmp];
            let primed = match self.otyp(otmp) {
                Some(K::CANDELABRUM_OF_INVOCATION) if self.spe(otmp) == 7 && item.obj.lamplit => {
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
        if arti_cursed {
            for line in Messages::invocation_fails(self.locale) {
                say(events, line);
            }
        } else if arti1_primed && arti2_primed {
            let soon = self.d(2, 6); // time til next intervene()
            self.mkinvokearea(events);
            self.plight.uevent.invoked = true;
            // in case she hasn't killed the Wizard yet, behave as if she just did
            self.plight.uevent.udemigod = true;
            if self.plight.udg_cnt == 0 || self.plight.udg_cnt > soon {
                self.plight.udg_cnt = soon;
            }
        } else {
            // at least one relic not prepared properly
            say(events, Messages::something_is_amiss(self.locale));
            self.raise_dead(events);
        }
    }

    /// Makes an undead monster in sight peaceful: one of her own side that is
    /// next to her becomes her pet, another flees.
    // C: spell.c deadbook_pacify_undead
    fn deadbook_pacify_undead(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let Some(ptr) = self.mdat(mtmp) else { return };
        let (undead, side) = (is_undead(ptr), i32::from(ptr.maligntyp.signum()));
        let at = self.arena.actors[mtmp].coord;
        if !(undead || self.is_vampshifter(mtmp)) || !self.cansee(at) {
            return;
        }
        self.arena.actors[mtmp].is_peaceful = true;
        if side == alignment_type(self.hero_alignment()) && dist2(self.hero_coord(), at) < 4 {
            let tame = self.arena.actors[mtmp].tameness;
            if tame == 0 {
                self.tamedog(mtmp, None, true, events);
            } else if tame < 20 {
                self.arena.actors[mtmp].tameness += 1;
            }
        } else {
            self.monflee(mtmp, 0, false, true, events);
        }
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
        self.unturn_dead(self.player_id, events); // what she carries
                                                  // last place some monsters around you
        self.mkundead(here, true, MmFlags::NO_MINVENT, events);
    }
}

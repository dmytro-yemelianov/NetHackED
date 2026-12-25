//! `doseduce`'s rings of adornment (mhitu.c:2018-2109): a succubus asks for
//! one or takes it, an incubus asks her to wear one or puts it on.

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::grammar::the;
use nethacked_i18n::objnam;
use nethacked_i18n::Messages;

use super::Step;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::question::{MonsterStage, QuestionKind, Seduction, Undress};
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// One object of the hero's pack in `doseduce`'s loop.
    // C: mhitu.c doseduce
    pub(super) fn ring_step(
        &mut self,
        mon: ActorId,
        s: &mut Seduction,
        ring: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Step {
        if self.otyp(ring) != Some(K::RIN_ADORNMENT) {
            return Step::Next;
        }
        if s.fem {
            if self.worn.owornmask(ring).bits() != 0 && self.worn_gloves().is_some() {
                // don't take off worn ring if gloves are in the way
                if !std::mem::replace(&mut s.tried_gloves, true)
                    && self.mayberem(mon, s, Undress::Gloves, Some(ring), events)
                {
                    return Step::Asked;
                }
                if self.worn_gloves().is_some() {
                    return Step::Next; // next ring might not be worn
                }
            }
            return self.succubus_asks(mon, s, ring, events);
        }
        let (l, r) = (self.worn.uleft, self.worn.uright);
        let adorns = |w: &Self, o: Option<ItemId>| w.otyp(o) == Some(K::RIN_ADORNMENT);
        if l.is_some() && r.is_some() && adorns(self, l) && adorns(self, r) {
            return Step::Break;
        }
        if Some(ring) == l || Some(ring) == r {
            return Step::Next;
        }
        if self.worn_gloves().is_some() {
            // don't put on ring if gloves are in the way
            if !std::mem::replace(&mut s.tried_gloves, true)
                && self.mayberem(mon, s, Undress::Gloves, Some(ring), events)
            {
                return Step::Asked;
            }
            if self.worn_gloves().is_some() {
                return Step::Break; // no point trying further rings
            }
        }
        self.incubus_asks(mon, s, ring, events)
    }

    /// C `uarmg`.
    fn worn_gloves(&self) -> Option<ItemId> {
        self.undress_piece(Undress::Gloves)
    }

    /// The answer to `mayberem`'s question about the gloves before `ring`,
    /// and the rest of the ring's turn.
    pub(super) fn ring_gloves_answered(
        &mut self,
        mon: ActorId,
        s: &mut Seduction,
        ring: ItemId,
        yes: bool,
        events: &mut Vec<GameEvent>,
    ) -> Step {
        if let Some(gloves) = self.worn_gloves().filter(|_| yes) {
            self.remove_worn_item(gloves, false, events);
        }
        match (self.worn_gloves().is_some(), s.fem) {
            (true, true) => Step::Next,
            (true, false) => Step::Break,
            (false, true) => self.succubus_asks(mon, s, ring, events),
            (false, false) => self.incubus_asks(mon, s, ring, events),
        }
    }

    /// The answer to her question about `ring`, and the rest of its turn.
    pub(super) fn ring_answered(
        &mut self,
        mon: ActorId,
        s: &mut Seduction,
        ring: ItemId,
        yes: bool,
        events: &mut Vec<GameEvent>,
    ) -> Step {
        match (yes, s.fem) {
            (false, _) => Step::Next,
            (true, true) => {
                self.succubus_takes(mon, ring, events);
                Step::Next
            }
            (true, false) => self.incubus_puts_on(mon, s, ring, events),
        }
    }

    /// Her question about `ring`, when `!Deaf && rn2(20) < ACURR(A_CHA)`:
    /// `safe_qbuf` with `xname`, then `simpleonames` for a name too long.
    fn ask_for_ring(&mut self, mon: ActorId, s: &Seduction, ring: ItemId, wear: bool) -> RingAsk {
        if self.deaf() || self.rn2(20) as i32 >= self.acurr(Attr::Cha) {
            return RingAsk::NotAsked;
        }
        let (prefix, suffix, last_r) = Messages::ring_looks_pretty(wear, self.locale);
        let prompt = self.safe_qbuf_observe(
            prefix,
            suffix,
            ring,
            &objnam::xname,
            Some(&objnam::simpleonames),
            last_r,
        );
        self.makeknown(K::RIN_ADORNMENT);
        let stage = MonsterStage::SeduceRing {
            ring,
            gloves: false,
            seduction: s.clone(),
        };
        match self.ask_monster(mon, prompt, QuestionKind::YesNo, stage) {
            None => RingAsk::Waits,
            Some(reply) => RingAsk::Answered(reply == Reply::Yes),
        }
    }

    /// A succubus asks for `ring` or takes it.
    fn succubus_asks(
        &mut self,
        mon: ActorId,
        s: &Seduction,
        ring: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Step {
        match self.ask_for_ring(mon, s, ring, false) {
            RingAsk::Waits => return Step::Asked,
            RingAsk::Answered(false) => return Step::Next,
            RingAsk::Answered(true) => {}
            RingAsk::NotAsked => {
                let theirs = self.yname_observe(ring);
                say(
                    events,
                    &Messages::takes_the_ring(&s.who, &theirs, self.locale),
                );
            }
        }
        self.succubus_takes(mon, ring, events);
        Step::Next
    }

    /// The succubus has `ring`.
    fn succubus_takes(&mut self, mon: ActorId, ring: ItemId, events: &mut Vec<GameEvent>) {
        self.makeknown(K::RIN_ADORNMENT);
        // might be in left or right ring slot or weapon/alt-wep/quiver
        if self.worn.owornmask(ring).bits() != 0 {
            self.remove_worn_item(ring, false, events);
        }
        self.freeinv(ring, events);
        self.mpickobj(mon, ring, events);
    }

    /// An incubus asks the hero to wear `ring` or puts it on.
    fn incubus_asks(
        &mut self,
        mon: ActorId,
        s: &Seduction,
        ring: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Step {
        match self.ask_for_ring(mon, s, ring, true) {
            RingAsk::Waits => return Step::Asked,
            RingAsk::Answered(false) => return Step::Next,
            RingAsk::Answered(true) => {}
            RingAsk::NotAsked => {
                let theirs = self.yname_observe(ring);
                for line in Messages::prettier_wearing(&s.who, &theirs, self.locale) {
                    say(events, &line);
                }
            }
        }
        self.incubus_puts_on(mon, s, ring, events)
    }

    /// The incubus puts `ring` on a free hand, or in place of a ring that is
    /// no ring of adornment.
    fn incubus_puts_on(
        &mut self,
        mon: ActorId,
        s: &Seduction,
        ring: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Step {
        self.makeknown(K::RIN_ADORNMENT);
        let (l, r) = (self.worn.uleft, self.worn.uright);
        let adorns = |w: &Self, o: Option<ItemId>| w.otyp(o) == Some(K::RIN_ADORNMENT);
        let (old, mask) = if r.is_none() || l.is_none() {
            let right = r.is_none();
            let name = the(&self.xname_observe(ring));
            let hand = self.body_part(self.player_id, Part::Hand);
            say(
                events,
                &Messages::puts_ring_on(&s.who, &name, right, hand, self.locale),
            );
            let mask = if right {
                WornMask::W_RINGR
            } else {
                WornMask::W_RINGL
            };
            (None, mask)
        } else if !adorns(self, r) {
            (r, WornMask::W_RINGR)
        } else if !adorns(self, l) {
            (l, WornMask::W_RINGL)
        } else {
            return Step::Next; // C: impossible("ring replacement")
        };
        if let Some(old) = old {
            // the "replaces" message might be inaccurate if hero's location
            // changes and the process gets interrupted
            let (was, now) = (self.yname_observe(old), self.yname_observe(ring));
            say(
                events,
                &Messages::replaces_ring(&s.who, &was, &now, self.locale),
            );
            self.ring_gone(old, events);
            // ring removal might cause loss of levitation which could drop
            // hero onto trap that transports hero somewhere else
            if self.carry.goto.utotype != 0 || !self.m_next2u(mon) {
                return Step::Return(1);
            }
        }
        self.setworn_said(Some(ring), mask, events);
        self.ring_on(ring, events);
        let line = self.prinv(None, ring, None, 0);
        say(events, &line);
        Step::Next
    }
}

/// How her question about a ring went.
enum RingAsk {
    /// Deaf, or by her charisma: no question.
    NotAsked,
    /// It waits for the hero's answer.
    Waits,
    /// Answered at once (another question was pending): yes or no.
    Answered(bool),
}

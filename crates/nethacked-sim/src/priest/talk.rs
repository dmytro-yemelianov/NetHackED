//! The hero talks to a priest (card T1, C priest.c `priest_talk`): he spurns
//! her, gives a poor one alms, or asks for her gold and rewards it.

#![allow(clippy::ptr_arg)] // the seams keep C's `events` vector for their callers

use nethacked_arena::ActorId;
use nethacked_core::{adjalign, alignlim};
use nethacked_data::props::intrinsic::{FROMOUTSIDE, INTRINSIC};
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_dungeon::room::rtype::TEMPLE;
use nethacked_i18n::{Messages, PriestThanks as T};
use serde::{Deserialize, Serialize};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::minion::scan_long;
use crate::world::{say, SimulationWorld};

use super::query::ALGN_SINNED;

/// What `priest_talk` asks of a hero with gold: C's `suggested` (the
/// base), `quan` and `bribe`'s question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriestAsk {
    pub suggested: i64,
    pub quan: i64,
    /// "How much will you offer (suggested: %ld or %ld)?"
    pub prompt: String,
}

impl SimulationWorld {
    /// C `priest_talk(priest)`: the hero #chats with a priest.
    // C: priest.c priest_talk
    pub fn priest_talk(&mut self, priest: ActorId, events: &mut Vec<GameEvent>) {
        let rec = &self.arena.actors[priest];
        let coaligned = self.p_coaligned(rec);
        let strayed = self.alignment_record < 0;
        // KMH, conduct: !u.uconduct.gnostic++
        self.conducts.atheist = false;
        // not modelled: the livelog of the first consultation (M8)
        let rec = &self.arena.actors[priest];
        if rec.is_fleeing || (!rec.mon.ispriest && coaligned && strayed) {
            let who = self.priest_monnam(rec, true);
            say(events, &Messages::wants_nothing_to_do(&who, self.locale));
            self.arena.actors[priest].is_peaceful = false;
            return;
        }
        // priests don't chat unless peaceful and in their own temple
        let helpless = rec.mon.msleeping || !rec.mon.mcanmove;
        if !self.inhistemple(Some(priest)) || !rec.is_peaceful || helpless {
            return self.priest_cranky(priest, helpless, events);
        }
        // you desecrated the temple and now you want to chat?
        let in_temple = !self.in_rooms(rec.coord, TEMPLE).is_empty();
        if rec.is_peaceful && in_temple && !self.has_shrine(Some(priest)) {
            // not modelled: SetVoice (M8)
            say(events, Messages::begone_desecratest(self.locale));
            self.arena.actors[priest].is_peaceful = false;
            return;
        }
        if self.money_cnt() == 0 {
            return self.priest_alms(priest, coaligned && !strayed, events);
        }
        let ask = self.priest_asks(priest, events);
        self.ask_offer(priest, ask); // answer_priest goes on
    }

    /// `priest_talk` of a priest who will not talk: one out of his temple,
    /// angry or helpless.
    // C: priest.c priest_talk
    fn priest_cranky(&mut self, priest: ActorId, helpless: bool, events: &mut Vec<GameEvent>) {
        if helpless {
            let who = self.priest_monnam(&self.arena.actors[priest], true);
            let his = self.mhis(priest);
            say(
                events,
                &Messages::breaks_out_of_reverie(&who, his, self.locale),
            );
            let m = &mut self.arena.actors[priest].mon;
            (m.mfrozen, m.msleeping, m.mcanmove) = (0, false, true);
        }
        self.arena.actors[priest].is_peaceful = false;
        // not modelled: SetVoice (M8)
        let n = self.rn2(3);
        say(events, Messages::cranky_priest(n, self.locale));
    }

    /// `priest_talk` of a hero without gold: alms from a priest of her god
    /// to a hero who has not strayed.
    // C: priest.c priest_talk
    fn priest_alms(&mut self, priest: ActorId, kin: bool, events: &mut Vec<GameEvent>) {
        let who = self.priest_monnam(&self.arena.actors[priest], true);
        if !kin {
            say(events, &Messages::priest_not_interested(&who, self.locale));
            return;
        }
        let pmoney = self.mon_money(priest);
        if pmoney > 0 {
            let hallu = self.hallucination().then(|| self.currency(pmoney));
            let line = Messages::gives_for_an_ale(&who, pmoney == 1, hallu.as_deref(), self.locale);
            say(events, &line);
            self.money2u(priest, if pmoney > 1 { 2 } else { 1 }, events);
        } else {
            say(events, &Messages::preaches_poverty(&who, self.locale));
        }
        self.exercise(Attr::Wis, true, events);
    }

    /// C `money_cnt(mon->minvent)`: the gold a monster carries.
    // C: hack.c money_cnt
    pub(crate) fn mon_money(&self, mon: ActorId) -> i64 {
        let gold = self
            .minvent(mon)
            .into_iter()
            .filter(|o| self.otyp(*o) == Some(K::GOLD_PIECE));
        gold.map(|o| i64::from(self.arena.items[o].quantity)).sum()
    }

    /// `priest_talk`'s request: the base of the donation, from the hero's
    /// peak level and the times she was a cheapskate, and the two sums it
    /// suggests.
    // C: priest.c priest_talk
    pub fn priest_asks(&mut self, priest: ActorId, events: &mut Vec<GameEvent>) -> PriestAsk {
        let epri = self.arena.actors[priest].mon.epri.as_ref();
        let cheapskate = epri.map_or(0, |e| e.cheapskate_count) as i32;
        // not modelled: u.ulevelpeak, which the engine does not keep apart
        // from u.ulevelmax (M7)
        let peak = i64::from(self.progress.level_max.max(1));
        let suggested = peak * i64::from(self.rn1(101, 150 + cheapskate * 40));
        let quan = (self.money_cnt() / (suggested * 3)).max(1);
        let (low, high) = (suggested * quan, suggested * quan * 2);
        let prompt = Messages::offer_prompt(low, high, self.locale);
        let who = self.priest_monnam(&self.arena.actors[priest], true);
        // not modelled: flags.debug, whose line tells the base (the interface, M8)
        say(
            events,
            &Messages::asks_contribution(&who, None, self.locale),
        );
        PriestAsk {
            suggested,
            quan,
            prompt,
        }
    }

    /// The rest of `priest_talk` once the hero answers `ask` with `buf`
    /// (`bribe`): what the priest says of the offer, and gives for it.
    // C: priest.c priest_talk
    pub fn priest_offer(
        &mut self,
        priest: ActorId,
        ask: &PriestAsk,
        buf: &str,
        events: &mut Vec<GameEvent>,
    ) {
        let coaligned = self.p_coaligned(&self.arena.actors[priest]);
        let strayed = self.alignment_record < 0;
        let offer = self.bribe(priest, scan_long(buf), events);
        let (suggested, base) = (ask.suggested, ask.suggested * ask.quan);
        // not modelled: SetVoice before each line (M8)
        if offer == 0 {
            say(events, Messages::priest_thanks(T::Regret, self.locale));
            if coaligned {
                self.adjalign_now(-1);
            }
            self.cheapskate(priest);
        } else if offer < base {
            if self.money_cnt() > offer * 2 {
                say(events, Messages::priest_thanks(T::Cheapskate, self.locale));
                self.cheapskate(priest);
            } else {
                say(events, Messages::priest_thanks(T::Thanks, self.locale));
                // give player some token
                self.exercise(Attr::Wis, true, events);
            }
        } else if offer < base * 2 {
            self.priest_blesses(offer, suggested, coaligned, events);
        } else if offer < base * 3 {
            self.priest_protects(offer, suggested, events);
        } else {
            self.priest_selfless(offer, coaligned, strayed, events);
        }
    }

    /// C `++*cheapskate`: one more time the hero gave too little.
    fn cheapskate(&mut self, priest: ActorId) {
        if let Some(epri) = self.arena.actors[priest].mon.epri.as_mut() {
            epri.cheapskate_count += 1;
        }
    }

    /// C `adjalign(n)` with the turn's limit.
    // not modelled: adj_erinys as the abuse grows (M7)
    // C: attrib.c adjalign
    pub(crate) fn adjalign_now(&mut self, n: i32) {
        let lim = alignlim(self.scheduler.turn);
        self.adjalign_with(n, lim);
    }

    /// C `adjalign(n)` with the limit `lim`: a loss also adds to
    /// `u.ualign.abuse`.
    // C: attrib.c adjalign
    pub(crate) fn adjalign_with(&mut self, n: i32, lim: i32) {
        if n < 0 {
            self.gods.ualign_abuse = self.gods.ualign_abuse.saturating_add(n.unsigned_abs());
        }
        self.alignment_record = adjalign(self.alignment_record, n, lim);
    }

    /// `priest_talk` of an offer of one to two times the request: a
    /// blessing of clairvoyance.
    // C: priest.c priest_talk
    fn priest_blesses(
        &mut self,
        offer: i64,
        suggested: i64,
        coaligned: bool,
        events: &mut Vec<GameEvent>,
    ) {
        say(events, Messages::priest_thanks(T::Pious, self.locale));
        if self.money_cnt() < offer * 2 && coaligned && self.alignment_record <= ALGN_SINNED {
            self.adjalign_now(1);
        }
        say(events, Messages::priest_thanks(T::Blessing, self.locale));
        let n = 500 * offer / suggested;
        let turns = self.rn1(n as u32, n as i32);
        self.incr_itimeout(Prop::Clairvoyant, turns);
    }

    /// `priest_talk` of an offer of two to three times the request: divine
    /// protection, a point for each two times the base.
    // C: priest.c priest_talk
    fn priest_protects(&mut self, mut offer: i64, suggested: i64, events: &mut Vec<GameEvent>) {
        let mut orig_ublessed = i64::from(self.divine_protection);
        // u.ublessed counts only with Protection that no worn gear gives
        if self.uprop(Prop::Protection).intrinsic & INTRINSIC == 0 {
            self.set_intrinsic(Prop::Protection, FROMOUTSIDE);
            orig_ublessed = -1; // force "rewarded" message
        }
        while offer >= 2 * suggested {
            let b = self.divine_protection;
            if b == 0 {
                self.divine_protection = self.rn1(3, 2) as u32;
            } else if b < 20 && (b < 9 || self.rn2(b) == 0) {
                self.divine_protection += 1;
            }
            offer -= 2 * suggested;
        }
        let line = match i64::from(self.divine_protection) > orig_ublessed {
            true => T::Rewarded,
            false => T::Selfless,
        };
        say(events, Messages::priest_thanks(line, self.locale));
    }

    /// `priest_talk` of an offer of three times the request or more: a
    /// cleansing of a hero who strayed long ago, else alignment.
    // C: priest.c priest_talk
    fn priest_selfless(
        &mut self,
        offer: i64,
        coaligned: bool,
        strayed: bool,
        events: &mut Vec<GameEvent>,
    ) {
        say(events, Messages::priest_thanks(T::Selfless, self.locale));
        if self.money_cnt() < offer * 2 && coaligned {
            // not modelled: u.ucleansed, the turn of the last cleansing, which
            // is 0 here as at the start (M7)
            if strayed && self.scheduler.turn > 5000 {
                self.alignment_record = 0; // cleanse thee
            } else {
                self.adjalign_now(2);
            }
        }
    }
}

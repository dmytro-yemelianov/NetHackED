//! A demon's blackmail (C minion.c `demon_talk`, `bribe`), and what it calls
//! that the engine lacked: shk.c `money2mon`, eat.c `reset_faint`.

use nethacked_arena::ActorId;
use nethacked_core::Reply;
use nethacked_data::mondata::is_dprince;
use nethacked_i18n::monnam::{a_monnam_cap, mon_nam};
use nethacked_i18n::Messages;

use super::sgn;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::makemon::STRAT_APPEARMSG;
use crate::monmove::RLOC_MSG;
use crate::peace::alignment_type;
use crate::question::{MonsterStage, QuestionKind};
use crate::world::{say, SimulationWorld};

/// C `sscanf(buf, "%ld", &offer) != 1 ? 0 : offer`: leading blanks, a sign
/// and digits; anything else is 0.
fn scan_long(buf: &str) -> i64 {
    let s = buf.trim_start();
    let (neg, digits) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let n = digits.bytes().take_while(u8::is_ascii_digit);
    let n = n.fold(0i64, |a, d| {
        a.saturating_mul(10).saturating_add(i64::from(d - b'0'))
    });
    if neg {
        -n
    } else {
        n
    }
}

impl SimulationWorld {
    /// C `demon_talk(mtmp)`: a peaceful demon next to the hero asks for her
    /// gold. 1: it went away (paid off, or a demon hero's kin); 0: it is
    /// hostile now. While her answer to its demand waits (`bribe`), 0 and the
    /// question is set ([`Self::monster_asks`]).
    // C: minion.c demon_talk
    pub fn demon_talk(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> i64 {
        // not modelled: currency()'s hallucinated names, ROLL_FROM(currencies) (invent.c:1546) (M5c, F193)
        if self.u_wield_art("ART_EXCALIBUR") || self.u_wield_art("ART_DEMONBANE") {
            let seen = self.canspotmon(&self.arena.actors[mtmp]);
            let who = seen.then(|| a_monnam_cap(&self.monster_view(mtmp), self.locale));
            say(
                events,
                &Messages::looks_very_angry(who.as_deref(), self.locale),
            );
            let m = &mut self.arena.actors[mtmp];
            (m.is_peaceful, m.is_tame, m.tameness) = (false, false, 0);
            self.set_malign(mtmp);
            return 0;
        }
        self.demon_talk_wakes(events);
        self.prince_appears(mtmp, events);
        if self.youmonst_data().is_some_and(|d| d.glyph == '&') {
            // Won't blackmail their own.
            let who = a_monnam_cap(&self.monster_view(mtmp), self.locale);
            if !self.deaf() {
                let female = self.hero_female();
                say(events, &Messages::good_hunting(&who, female, self.locale));
            } else if self.canseemon(&self.arena.actors[mtmp]) {
                say(events, &Messages::says_something(&who, self.locale));
            }
            if !self.tele_restrict(mtmp, events) {
                self.rloc(mtmp, RLOC_MSG, events);
            }
            return 1;
        }
        let Some(demand) = self.demand(mtmp, events) else {
            return 0;
        };
        if self.deaf() {
            return self.demon_talk_end(mtmp, demand, 0, events);
        }
        let prompt = Messages::bribe_prompt(self.locale).to_string();
        let stage = MonsterStage::Bribe { demand };
        match self.ask_monster(mtmp, prompt, QuestionKind::Text, stage) {
            Some(reply) => self.bribe_answered(mtmp, demand, &reply, events),
            None => 0,
        }
    }

    /// `demon_talk`: a fainted hero comes round, a busy one stops.
    // C: minion.c demon_talk
    fn demon_talk_wakes(&mut self, events: &mut Vec<GameEvent>) {
        if self.fainted() {
            self.reset_faint(events); // if fainted - wake up
            return;
        }
        self.stop_occupation(events);
        if self.moveloop.multi > 0 {
            self.nomul();
            let line = match self.moveloop.nomovemsg {
                Some(msg) => msg.text(self.locale),
                None => Messages::can_move_again(self.locale),
            };
            self.unmul(line, events);
        }
    }

    /// `demon_talk`'s slight advantage: an invisible prince shows itself.
    // C: minion.c demon_talk
    fn prince_appears(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let prince = self.mdat(mtmp).is_some_and(is_dprince);
        if !prince || !self.arena.actors[mtmp].mon.minvis {
            return;
        }
        let wasunseen = !self.canspotmon(&self.arena.actors[mtmp]);
        let m = &mut self.arena.actors[mtmp].mon;
        (m.minvis, m.perminvis) = (false, false);
        if wasunseen && self.canspotmon(&self.arena.actors[mtmp]) {
            let who = a_monnam_cap(&self.monster_view(mtmp), self.locale);
            say(events, &Messages::appears_before_you(&who, self.locale));
            self.arena.actors[mtmp].mon.mstrategy &= !STRAT_APPEARMSG;
        }
        self.shows_up(mtmp); // newsym
    }

    /// `demon_talk`'s demand, said; `None` when the hero has no gold or
    /// cannot move, and it turns hostile.
    // C: minion.c demon_talk
    fn demand(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> Option<i64> {
        let cash = self.money_cnt();
        let athome = self.inhell() && self.arena.actors[mtmp].mon.cham.is_none();
        let ours = alignment_type(self.hero_alignment()).signum() as i8;
        let theirs = self.mdat(mtmp).map_or(0, |d| sgn(d.maligntyp));
        let mut demand = (cash * (i64::from(self.rnd(80)) + 20 * i64::from(athome)))
            / (100 * (1 + i64::from(ours == theirs)));
        if demand == 0 || self.hero_helpless() {
            // you have no gold or can't move
            self.arena.actors[mtmp].is_peaceful = false;
            self.set_malign(mtmp);
            return None;
        }
        // unmeetable with the Amulet, or for a deaf hero (who won't pay);
        // 125: 5*25 in case hero has maximum possible charisma
        if self.mon_has_amulet(mtmp) || self.deaf() {
            demand = cash + i64::from(self.rn1(1000, 125));
        }
        let who = a_monnam_cap(&self.monster_view(mtmp), self.locale);
        if !self.deaf() {
            say(
                events,
                &Messages::demands_for_passage(&who, demand, self.locale),
            );
        } else if self.canseemon(&self.arena.actors[mtmp]) {
            say(events, &Messages::seems_demanding(&who, self.locale));
        }
        Some(demand)
    }

    /// The end of `demon_talk` with the hero's `offer`.
    // not modelled: livelog_printf of the bribe (M8)
    // C: minion.c demon_talk
    fn demon_talk_end(
        &mut self,
        mtmp: ActorId,
        demand: i64,
        offer: i64,
        events: &mut Vec<GameEvent>,
    ) -> i64 {
        let who = a_monnam_cap(&self.monster_view(mtmp), self.locale);
        if offer >= demand {
            say(events, &Messages::vanishes_laughing(&who, self.locale));
        } else if offer > 0
            && i64::from(self.rnd(5 * self.acurr(Attr::Cha) as u32)) > demand - offer
        {
            say(events, &Messages::scowls_and_vanishes(&who, self.locale));
        } else {
            say(events, &Messages::gets_angry_dots(&who, self.locale));
            self.arena.actors[mtmp].is_peaceful = false;
            self.set_malign(mtmp);
            return 0;
        }
        self.mongone(mtmp, events);
        1
    }

    /// The hero's answer to `bribe`'s question, then the rest of
    /// `demon_talk`: its result.
    // C: minion.c bribe
    pub(crate) fn bribe_answered(
        &mut self,
        mtmp: ActorId,
        demand: i64,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) -> i64 {
        // not modelled: currency()'s hallucinated names, ROLL_FROM(currencies) (invent.c:1546) (M5c, F193)
        let offer = match reply {
            Reply::Text(buf) => scan_long(buf),
            _ => 0, // Escape
        };
        let offer = self.bribe(mtmp, offer, events);
        self.demon_talk_end(mtmp, demand, offer, events)
    }

    /// C `bribe(mtmp, prompt)` after its `getlin`: what the hero gives.
    // C: minion.c bribe
    fn bribe(&mut self, mtmp: ActorId, mut offer: i64, events: &mut Vec<GameEvent>) -> i64 {
        let umoney = self.money_cnt();
        let who = mon_nam(&self.monster_view(mtmp), self.locale);
        if offer < 0 {
            say(events, &Messages::shortchange(&who, self.locale));
            return 0;
        } else if offer == 0 {
            say(events, Messages::you_refuse(self.locale));
            return 0;
        } else if offer >= umoney {
            say(events, &Messages::give_gold(&who, None, self.locale));
            offer = umoney;
        } else {
            say(events, &Messages::give_gold(&who, Some(offer), self.locale));
        }
        self.money2mon(mtmp, offer, events);
        offer
    }

    /// C `money2mon(mon, amount)`: `amount` of the hero's gold goes to
    /// `mon`. What it paid.
    // C: shk.c money2mon
    pub(crate) fn money2mon(
        &mut self,
        mon: ActorId,
        amount: i64,
        events: &mut Vec<GameEvent>,
    ) -> i64 {
        // C: impossible() for no payment, or more than she has
        if amount <= 0 || self.money_cnt() < amount {
            return 0;
        }
        // not modelled: `remove_worn_item` of quivered gold, as the purse is
        // no object that a slot can hold (M7)
        let ygold = self.purse_coins(amount as u32);
        self.add_to_minv(mon, ygold, events);
        amount
    }

    /// C `reset_faint()`: a fainted hero comes round now.
    // C's test is afternmv == unfaint, which u.uhs == FAINTED sets
    // C: eat.c reset_faint
    pub(crate) fn reset_faint(&mut self, events: &mut Vec<GameEvent>) {
        if self.fainted() {
            self.unmul(Messages::you_revive(self.locale), events);
        }
    }
}

//! What the hero is told of her credit and debt (card P1): C shk.c `shop_debt`,
//! `shopper_financial_report` and `credit_report`.

use nethacked_arena::{ActorId, Eshk};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::shk::query::after;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `shop_debt(eshkp)`: what she owes, for the bill and beside it.
    // C: shk.c shop_debt
    fn shop_debt(&self, shkp: ActorId) -> i64 {
        self.eshk(shkp).map_or(0, |e| e.debit) + self.addupbill(shkp)
    }

    /// C `shopper_financial_report()`: her credit and debt in the shop she is in, then in the
    /// others of the level. Its caller, invent.c `doprgold`, is the command `$`.
    // C: shk.c shopper_financial_report
    pub fn shopper_financial_report(&mut self, events: &mut Vec<GameEvent>) {
        let mut this_shkp = self.shop_keeper(self.inside_shop(self.hero_coord()));
        let credit = |w: &Self, m| w.eshk(m).map_or(0, |e: &Eshk| e.credit);
        if this_shkp.is_some_and(|m| credit(self, m) == 0 && self.shop_debt(m) == 0) {
            say(events, Messages::no_credit_or_debt(self.locale));
            this_shkp = None; // skip first pass
        }
        let first = if this_shkp.is_some() { 0 } else { 1 };
        for pass in first..=1 {
            let fmon = self.fmon();
            let mut chain = &fmon[..];
            while let Some(shkp) = self.next_shkp(chain, false) {
                chain = after(chain, shkp);
                let here = Some(shkp) == this_shkp;
                if here != (pass == 0) {
                    continue;
                }
                self.report_shop(shkp, here, events);
            }
        }
    }

    /// The two lines of one shop; `here` says that there is no credit or no debt.
    // C: shk.c shopper_financial_report
    fn report_shop(&mut self, shkp: ActorId, here: bool, events: &mut Vec<GameEvent>) {
        let shk = self.shkname(shkp);
        let (amt, shoptype) = self.eshk(shkp).map_or((0, 0), |e| (e.credit, e.shoptype));
        if amt != 0 {
            let unit = self.currency(amt);
            let at = Some((
                amt,
                unit.as_str(),
                shk.as_str(),
                Self::shtype_name(shoptype),
            ));
            say(events, &Messages::shop_credit(at, self.locale));
        } else if here {
            say(events, &Messages::shop_credit(None, self.locale));
        }
        let amt = self.shop_debt(shkp);
        if amt != 0 {
            let unit = self.currency(amt);
            say(
                events,
                &Messages::shop_debt(Some((&shk, amt, &unit)), self.locale),
            );
        } else if here {
            say(events, &Messages::shop_debt(None, self.locale));
        }
    }

    /// C `credit_report(shkp, idx, silent)`: `after` false takes the credit, the debit and the
    /// loan down, true tells which of them the event since then cost her. Its caller, explode.c
    /// `scatter`, is M6's.
    // C: shk.c credit_report
    pub fn credit_report(
        &mut self,
        shkp: ActorId,
        after: bool,
        silent: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let now = self
            .eshk(shkp)
            .map_or([0; 3], |e| [e.credit, e.debit, e.loan]);
        if !after {
            self.hero_rooms.credit_snap = [now, [0; 3]];
            return;
        }
        self.hero_rooms.credit_snap[1] = now;
        if silent {
            return;
        }
        let before = self.hero_rooms.credit_snap[0];
        let (credit, amt) = if now[0] < before[0] {
            (true, before[0] - now[0])
        } else if now[1] > before[1] {
            (false, now[1] - before[1])
        } else if now[2] > before[2] {
            (false, now[2] - before[2])
        } else {
            return;
        };
        let unit = self.currency(amt);
        say(
            events,
            &Messages::credit_change(credit, amt, &unit, self.locale),
        );
    }
}

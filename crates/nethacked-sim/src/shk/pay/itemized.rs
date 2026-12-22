//! The itemized bill (card P1): C shk.c `make_itemized_bill`, `sortbill_cmp`, `cheapest_item`,
//! `menu_pick_pay_items` and the first half of `pay_billed_items`.

use std::cmp::Reverse;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_i18n::{Messages, NoGold};

use crate::events::GameEvent;
use crate::question::{BillStatus, PayQuestion, PendingQuestion, QuestionRow, SortBillItem};
use crate::shk::COST_CONTENTS;
use crate::world::{say, SimulationWorld};

/// C `sortbill_cmp`: the used-up entries first, then the dearer, then by the bill's order. (C's
/// index of a container she owns is -1.)
// C: shk.c sortbill_cmp
fn sortbill_key(sbi: &SortBillItem) -> (bool, Reverse<i64>, Option<usize>) {
    (
        sbi.usedup > BillStatus::PartlyUsedUp,
        Reverse(sbi.cost),
        sbi.bidx,
    )
}

/// C `cheapest_item(ibillct, ibill)`.
// C: shk.c cheapest_item
fn cheapest_item(ibill: &[SortBillItem]) -> i64 {
    ibill.iter().map(|sbi| sbi.cost).min().unwrap_or(0)
}

impl SimulationWorld {
    /// C `make_itemized_bill(shkp, &ibill)`: the bill with an entry for the used-up part of a
    /// stack and one for the rest, and a container in place of what it holds.
    // C: shk.c make_itemized_bill
    pub(super) fn make_itemized_bill(&mut self, shkp: ActorId) -> Vec<SortBillItem> {
        let mut ibill: Vec<SortBillItem> = Vec::new();
        let billct = self.eshk(shkp).map_or(0, |e| e.billct());
        for bidx in 0..billct {
            let bp = *self.bill_mut(shkp, bidx);
            // find the object on the bill; impossible() if it is not there
            let Some(otmp) = self.bp_to_obj(&bp) else {
                continue;
            };
            let on_bill = self.level.billobjs.contains(&otmp);
            let quan = i64::from(self.arena.items[otmp].quantity);
            let entry = |obj, quan, cost, bidx, usedup| SortBillItem {
                obj,
                cost,
                quan,
                bidx,
                usedup,
                queuedpay: false,
            };
            if quan == 0 || on_bill {
                // completely used up; restore quantity from when it was first unpaid
                self.arena.items[otmp].quantity = bp.bquan as u32;
                self.bill_mut(shkp, bidx).useup = true;
            } else if quan < bp.bquan {
                // partly used up: the intact portion will be a separate entry
                let used = bp.bquan - quan;
                let status = BillStatus::PartlyUsedUp;
                ibill.push(entry(otmp, used, bp.price * used, Some(bidx), status));
            }
            let quan = i64::from(self.arena.items[otmp].quantity);
            let contained = matches!(
                self.arena.items[otmp].location,
                ItemLocation::InContainer(_)
            );
            if on_bill {
                let status = BillStatus::FullyUsedUp;
                ibill.push(entry(
                    otmp,
                    bp.bquan,
                    bp.price * bp.bquan,
                    Some(bidx),
                    status,
                ));
            } else if contained || self.has_contents(otmp) {
                self.itemize_container(otmp, bidx, &mut ibill);
            } else {
                // ordinary unpaid; might be an empty shop-owned container
                let status = if quan < bp.bquan {
                    BillStatus::PartlyIntact
                } else {
                    BillStatus::FullyIntact
                };
                ibill.push(entry(otmp, quan, bp.price * quan, Some(bidx), status));
            }
        }
        ibill.sort_by_key(sortbill_key);
        ibill
    }

    /// The outermost container of `item`, or `item` itself with something in it, as one entry.
    // C: shk.c make_itemized_bill
    fn itemize_container(&self, item: ItemId, bidx: usize, ibill: &mut Vec<SortBillItem>) {
        let mut cknown = true; // assume container contents are known
        let mut otmp = item;
        while let ItemLocation::InContainer(c) = self.arena.items[otmp].location {
            otmp = c;
            cknown &= self.arena.items[otmp].obj.cknown;
        }
        let holds = if cknown {
            BillStatus::KnownContainer
        } else {
            BillStatus::UndisclosedContainer
        };
        // only include first instance
        if let Some(sbi) = ibill.iter_mut().find(|sbi| sbi.obj == otmp) {
            if sbi.usedup == BillStatus::FullyIntact {
                sbi.usedup = holds;
            }
            return;
        }
        ibill.push(SortBillItem {
            obj: otmp,
            cost: self.unpaid_cost(otmp, COST_CONTENTS),
            quan: 1,
            bidx: self.arena.items[otmp].obj.unpaid.then_some(bidx),
            // an unpaid container without any unpaid contents is 'FullyIntact'
            usedup: if otmp == item {
                BillStatus::FullyIntact
            } else {
                holds
            },
            queuedpay: false,
        });
    }

    /// The bill of `shkp`, up to its menu: whether the menu is up. `paid`: a debt was.
    // not modelled: menustyle:traditional and `m p`, which ask "Itemized billing?" and then for
    // each object ("%s for %ld %s.  Pay?"); the engine has the default style's menu alone (the interface, M8)
    // C: shk.c dopay
    // C: shk.c pay_billed_items
    pub(super) fn ask_for_items(
        &mut self,
        shkp: ActorId,
        stashed: bool,
        paid: &mut bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let ibill = self.make_itemized_bill(shkp);
        let credit = self.eshk(shkp).map_or(0, |e| e.credit);
        let umoney = self.money_cnt();
        if umoney == 0 && credit == 0 {
            let line = Messages::no_gold(NoGold::NorCredit(*paid), stashed, self.locale);
            say(events, &line);
            return false;
        }
        let Some(first) = ibill.first() else {
            return false; // C panics: no object of the bill is found
        };
        if umoney + credit < cheapest_item(&ibill) {
            let bill = self.eshk(shkp).map_or(&[][..], |e| &e.bill[..]);
            let partly = bill.first().is_some_and(|bp| {
                let otmp = self.bp_to_obj(bp);
                otmp.is_some_and(|o| i64::from(self.arena.items[o].quantity) < bp.bquan)
            });
            let more_than_one =
                bill.len() > 1 || partly || first.usedup == BillStatus::UndisclosedContainer;
            let line = Messages::cant_buy_any(more_than_one, bill.len() > 1, self.locale);
            say(events, &line);
            if stashed {
                say(events, Messages::maybe_gold_stashed(self.locale));
            }
            return false;
        }
        self.menu_pick_pay_items(shkp, ibill, *paid);
        true
    }

    /// C `menu_pick_pay_items(ibillct, ibill)`: the entries in a menu, the used-up ones under a
    /// heading of their own; [`Self::answer_pay`] takes the choice.
    // C: shk.c menu_pick_pay_items
    fn menu_pick_pay_items(&mut self, shkp: ActorId, ibill: Vec<SortBillItem>, paid: bool) {
        let largest = ibill.iter().map(|sbi| sbi.cost).max().unwrap_or(0);
        let width = largest.max(0).to_string().len();
        let used = |i: usize| {
            ibill
                .get(i)
                .is_some_and(|s| s.usedup <= BillStatus::PartlyUsedUp)
        };
        let mut heads = Vec::new();
        if used(0) {
            heads.push((
                0,
                Messages::pay_heading(true, used(1), self.locale).to_string(),
            ));
        }
        // the letters C gives a menu's rows, anew on each page of 52
        let letters: Vec<char> = ('a'..='z').chain('A'..='Z').collect();
        let mut rows = Vec::new();
        for (i, sbi) in ibill.iter().enumerate() {
            // the "unpaid items" header is only shown if the "used up items" one was
            if i > 0 && used(i - 1) && !used(i) {
                let many = i < ibill.len() - 1;
                heads.push((
                    i,
                    Messages::pay_heading(false, many, self.locale).to_string(),
                ));
            }
            let save_quan = self.arena.items[sbi.obj].quantity;
            self.arena.items[sbi.obj].quantity = sbi.quan as u32; // in case it's partly used
            let name = self.paydoname(sbi.obj);
            self.arena.items[sbi.obj].quantity = save_quan;
            // no hallucinatory currency: the shopkeeper isn't hallucinating
            rows.push(QuestionRow {
                item: sbi.obj,
                letter: letters[i % letters.len()],
                text: Messages::pay_row(sbi.cost, width, &name, self.locale),
            });
        }
        self.pending = Some(PendingQuestion::Pay(PayQuestion {
            shkp,
            rows,
            heads,
            prompt: Messages::pay_for_which(self.locale).into(),
            ibill,
            paid,
            spent: 0,
        }));
    }

    /// C `paydoname(obj)`: `doname` for the itemized bill, without the price, and of a container
    /// that holds something whose it is instead of how much is in it.
    // C: objnam.c paydoname
    pub fn paydoname(&mut self, obj: ItemId) -> String {
        let contents = self.has_contents(obj);
        let save_cknown = self.arena.items[obj].obj.cknown;
        if contents {
            self.arena.items[obj].obj.cknown = false;
        }
        self.move_ctx.suppress_price += 1;
        let name = self.doname_observe(obj);
        self.move_ctx.suppress_price -= 1;
        self.arena.items[obj].obj.cknown = save_cknown;
        if !contents {
            return name;
        }
        let o = &self.arena.items[obj].obj;
        // no_charge: buy_container's mark of a container that has just been purchased
        Messages::paydoname(&name, o.unpaid, o.no_charge, self.locale)
    }
}

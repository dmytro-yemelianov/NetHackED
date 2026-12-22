//! What the hero buys from the itemized bill (card P1): C shk.c `pay_billed_items`,
//! `update_bill`, `dopayobj`, `buy_container`, `reject_purchase` and `insufficient_funds`; and
//! `shk_names_obj` (P2's), which tells of it.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::mondata::nolimbs;
use nethacked_data::{objclass_of, ItemKindId as K};
use nethacked_i18n::{Deal, Messages, NoGold, NotSold};
use nethacked_types::ItemClass;

use crate::events::GameEvent;
use crate::question::{BillStatus, SortBillItem};
use crate::shk::COST_CONTENTS;
use crate::world::{say, SimulationWorld};

/// C's `PAY_*` (shk.c:17). `PAY_BROKE` is of item-by-item paying alone.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purchase {
    /// `PAY_BUY`.
    Buy,
    /// `PAY_CANT`: too poor.
    Cant,
    /// `PAY_SKIP`.
    Skip,
}

/// What `buy_container` returns when it bought nothing.
enum NotBought {
    /// 1: rejected, message given.
    Told,
    /// 2: rejected, the caller gives the message.
    Untold,
}

impl SimulationWorld {
    /// C `pay_billed_items` after its menu: the entries chosen, one by one while she has the
    /// gold or the credit. False if one could not be bought.
    // C: shk.c pay_billed_items
    pub(crate) fn pay_queued(
        &mut self,
        shkp: ActorId,
        ibill: &mut [SortBillItem],
        paid: &mut bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        for indx in 0..ibill.len() {
            if !ibill[indx].queuedpay {
                continue;
            }
            let otmp = ibill[indx].obj; // ordinary object or outermost container
            let buy = if ibill[indx].usedup >= BillStatus::KnownContainer {
                match self.buy_container(shkp, indx, ibill, events) {
                    Ok(()) => Purchase::Buy,
                    Err(why) => {
                        if matches!(why, NotBought::Untold) {
                            let bag = self.simpleonames(otmp);
                            say(events, &Messages::remove_unpaid_items(&bag, self.locale));
                        }
                        Purchase::Cant
                    }
                }
            } else {
                let Some(bidx) = ibill[indx].bidx else {
                    continue;
                };
                let consumed = ibill[indx].usedup <= BillStatus::PartlyUsedUp;
                let buy = self.dopayobj(shkp, bidx, otmp, consumed, false, events);
                if buy == Purchase::Buy {
                    self.update_bill(Some(indx), ibill, shkp, bidx, otmp);
                }
                buy
            };
            match buy {
                Purchase::Cant => return false,
                Purchase::Skip => {}
                Purchase::Buy => *paid = true,
            }
        }
        true
    }

    /// C `update_bill(indx, ibillct, ibill, eshkp, bp, paiditem)`: `paiditem` has been bought and
    /// leaves the bill; of a partly used stack only the used-up part does. `indx` is `None` for
    /// an object in a container.
    // C: shk.c update_bill
    fn update_bill(
        &mut self,
        indx: Option<usize>,
        ibill: &mut [SortBillItem],
        shkp: ActorId,
        bp: usize,
        paiditem: ItemId,
    ) {
        if indx.is_some_and(|i| ibill[i].usedup == BillStatus::PartlyUsedUp) {
            // the intact part can't be bought until this one has been paid for
            self.bill_mut(shkp, bp).bquan = i64::from(self.arena.items[paiditem].quantity);
            let intact =
                |s: &&mut SortBillItem| s.obj == paiditem && s.usedup == BillStatus::PartlyIntact;
            if let Some(sbi) = ibill.iter_mut().find(intact) {
                sbi.usedup = BillStatus::FullyIntact;
            }
            return;
        }
        self.arena.items[paiditem].obj.unpaid = false; // clear before maybe deallocating
        if self.level.billobjs.contains(&paiditem) {
            self.level.billobjs.retain(|&o| o != paiditem);
            self.dealloc_obj(paiditem);
        }
        // the last entry goes into the vacated slot
        let Some(eshkp) = self.eshk_mut(shkp) else {
            return;
        };
        eshkp.bill.swap_remove(bp);
        let newebillct = eshkp.billct();
        for sbi in ibill.iter_mut().filter(|s| s.bidx == Some(newebillct)) {
            sbi.bidx = Some(bp);
        }
    }

    /// C `dopayobj(shkp, bp, obj, which, itemize, unseen)`: she pays for `obj`, entry `bp` of the
    /// bill: for the used-up part of it if `consumed`. An `unseen` one is not named.
    // not modelled: `itemize`, the question for each object of menustyle:traditional (the interface, M8)
    // C: shk.c dopayobj
    fn dopayobj(
        &mut self,
        shkp: ActorId,
        bp: usize,
        obj: ItemId,
        consumed: bool,
        unseen: bool,
        events: &mut Vec<GameEvent>,
    ) -> Purchase {
        let bill = *self.bill_mut(shkp, bp);
        let save_quan = self.arena.items[obj].quantity;
        let contents = self.has_contents(obj) && self.unpaid_cost(obj, COST_CONTENTS) != 0;
        if !self.arena.items[obj].obj.unpaid && !bill.useup && !contents {
            return Purchase::Buy; // impossible("Paid object on bill??")
        }
        // part of the original quantity may have been used up while part remains unpaid
        let mut quan = i64::from(save_quan);
        if consumed {
            // either completely used up (simple), or split needed
            quan = if bill.bquan > quan {
                bill.bquan - quan // the amount used up
            } else {
                bill.bquan
            };
        }
        let ltmp = bill.price * quan;
        self.arena.items[obj].quantity = quan as u32; // to be used by doname()
        self.move_ctx.suppress_price += 1; // affects containers
        let buy = if quan < bill.bquan && !consumed {
            // shk won't sell the intact portion until the used up portion has been paid for
            self.reject_purchase(shkp, obj, bill.bquan, events);
            Purchase::Skip
        } else if self.insufficient_funds(shkp, obj, ltmp, events) {
            Purchase::Cant
        } else {
            self.pay(ltmp, shkp, events);
            if !unseen {
                let deal = if consumed {
                    Deal::PaidFor
                } else {
                    Deal::Bought
                };
                self.shk_names_obj(shkp, obj, deal, ltmp, events);
            }
            Purchase::Buy
        };
        // restore obj to original state
        self.arena.items[obj].quantity = save_quan;
        self.move_ctx.suppress_price -= 1;
        buy
    }

    /// The bill's entries for what `container` holds, by `o_id`, the container's own last.
    // C: shk.c buy_container
    fn unpaid_in_container(
        &mut self,
        shkp: ActorId,
        container: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Result<Vec<u32>, NotBought> {
        let (o_id, unpaid) = {
            let o = &self.arena.items[container].obj;
            (o.o_id, o.unpaid)
        };
        let mut boids = Vec::new();
        let bill = self.eshk(shkp).map_or(Vec::new(), |e| e.bill.clone());
        for bp in bill {
            let Some(otmp) = self.bp_to_obj(&bp) else {
                // impossible("Can't find contained item on shop bill")
                return Err(NotBought::Untold);
            };
            let mut otop = otmp;
            while let ItemLocation::InContainer(c) = self.arena.items[otop].location {
                otop = c;
            }
            if otop != container {
                continue;
            }
            // check for partly intact portion of partly used item
            if i64::from(self.arena.items[otmp].quantity) < bp.bquan {
                self.reject_purchase(shkp, otmp, bp.bquan, events);
                return Err(NotBought::Told);
            }
            if bp.bo_id != o_id {
                boids.push(bp.bo_id);
            }
        }
        if unpaid {
            boids.push(o_id);
        }
        Ok(boids)
    }

    /// C `buy_container(shkp, indx, ibillct, ibill)`: the unpaid contents of a container without
    /// itemizing, and the container itself if it is unpaid too.
    // not modelled: `simpleonames` in its two impossible() lines (M8)
    // C: shk.c buy_container
    fn buy_container(
        &mut self,
        shkp: ActorId,
        indx: usize,
        ibill: &mut [SortBillItem],
        events: &mut Vec<GameEvent>,
    ) -> Result<(), NotBought> {
        let (container, totalcost) = (ibill[indx].obj, ibill[indx].cost);
        // no-gold first, then not-enough-gold
        if self.insufficient_funds(shkp, container, 0, events)
            || self.insufficient_funds(shkp, container, totalcost, events)
        {
            return Err(NotBought::Told);
        }
        let own_id = self.arena.items[container].obj.o_id;
        let unpaidcontainer = self.arena.items[container].obj.unpaid;
        let boids = self.unpaid_in_container(shkp, container, events)?;
        let mut buycount = 0;
        for boid in boids {
            let bill = self.eshk(shkp).map_or(&[][..], |e| &e.bill[..]);
            let found = bill.iter().position(|bp| bp.bo_id == boid);
            let Some((bp, otmp)) = found.and_then(|i| Some((i, self.bp_to_obj(&bill[i])?))) else {
                return Err(NotBought::Untold); // impossible: it disappeared from bill
            };
            // feedback just for container+contents, even when those contents are known
            if self.dopayobj(shkp, bp, otmp, false, true, events) != Purchase::Buy {
                continue; // impossible("Buying contents failed unexpectedly")
            }
            let own = (boid == own_id).then_some(indx);
            self.update_bill(own, ibill, shkp, bp, otmp);
            buycount += 1;
        }
        if buycount == 0 {
            return Err(NotBought::Untold);
        }
        // the name is to reflect the container's state before purchase
        if unpaidcontainer {
            let o = &mut self.arena.items[container].obj;
            (o.unpaid, o.no_charge) = (true, true);
        }
        self.shk_names_obj(shkp, container, Deal::Bought, totalcost, events);
        let o = &mut self.arena.items[container].obj;
        (o.unpaid, o.no_charge) = (false, false);
        Ok(())
    }

    /// C `reject_purchase(shkp, obj, billed_quan)`: the used-up part of `obj`'s stack is to be
    /// paid for before the intact one.
    // not modelled: SetVoice (M8)
    // C: shk.c reject_purchase
    fn reject_purchase(
        &mut self,
        shkp: ActorId,
        obj: ItemId,
        billed_quan: i64,
        events: &mut Vec<GameEvent>,
    ) {
        let intact_quan = self.arena.items[obj].quantity;
        // temporarily change obj to refer to the used up portion
        self.arena.items[obj].quantity = (billed_quan - i64::from(intact_quan)) as u32;
        let angry = self.shk_angry(shkp);
        let item = self.simpleonames(obj); // short name suffices
        let shk = self.shknam_cap(shkp);
        let bag = match self.arena.items[obj].location {
            ItemLocation::InContainer(c) => Some(self.thesimpleoname(c)),
            _ => None,
        };
        let what = if !self.deaf() && !self.muteshk(shkp) {
            NotSold::Spoken {
                many: intact_quan != 1,
                inside: bag.as_deref(),
            }
        } else {
            NotSold::Shown {
                shk: &shk,
                limbs: !self.mdat(shkp).is_some_and(nolimbs),
            }
        };
        let line = Messages::pay_for_other_first(what, &item, angry, self.locale);
        say(events, &line);
        self.arena.items[obj].quantity = intact_quan;
    }

    /// C `insufficient_funds(shkp, item, cost)`: she has no gold and no credit (`cost` 0), or
    /// less than `cost` of both.
    // C: shk.c insufficient_funds
    fn insufficient_funds(
        &mut self,
        shkp: ActorId,
        item: ItemId,
        cost: i64,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let ecredit = self.eshk(shkp).map_or(0, |e| e.credit);
        let funds = self.money_cnt() + ecredit;
        let line = if cost == 0 && funds == 0 {
            let seem = self.hidden_gold(true) > 0;
            Messages::no_gold(NoGold::NorCredit(true), seem, self.locale)
        } else if cost != 0 && funds < cost {
            let seem = self.hidden_gold(true) > 0;
            let name = self.paydoname(item);
            Messages::not_gold_enough(seem, ecredit > 0, &name, self.locale)
        } else {
            return false;
        };
        say(events, &line);
        true
    }

    /// C `shk_names_obj(shkp, obj, fmt, amt, arg)`: the shopkeeper tells what she bought or sold,
    /// and what an ordinary weapon, armor, scroll or book of his trade is.
    // C: shk.c shk_names_obj
    pub fn shk_names_obj(
        &mut self,
        shkp: ActorId,
        obj: ItemId,
        deal: Deal,
        amt: i64,
        events: &mut Vec<GameEvent>,
    ) {
        let mut was_unknown = !self.arena.items[obj].obj.dknown;
        self.observe_object(obj);
        // real name only if the object is within the shk's area of expertise
        let class = self.oclass(obj);
        let plain = matches!(
            class,
            Some(ItemClass::Weapon | ItemClass::Armor | ItemClass::Scroll | ItemClass::Spellbook)
        ) || self.otyp(obj) == Some(K::MIRROR);
        let kind = self.otyp(obj).filter(|&k| !objclass_of(k).magic);
        if let Some(kind) = kind.filter(|_| plain && self.saleable(shkp, obj)) {
            was_unknown |= !self.oc_name_known(kind);
            self.makeknown(kind);
        }
        let name = self.paydoname(obj);
        // an alternate message when extra information is being provided
        let them = was_unknown.then_some(self.arena.items[obj].quantity > 1);
        let line = Messages::shk_names_obj(deal, &name, amt, them, self.locale);
        say(events, &line);
    }
}

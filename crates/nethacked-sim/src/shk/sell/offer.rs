//! The shopkeeper's offer (C shk.c `sellobj`): what it says, and what the hero's answer does.

use nethacked_i18n::{objnam, Deal, Messages, Offer, SoldInside};

use crate::events::GameEvent;
use crate::question::{PendingQuestion, Sale, SellQuestion};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `sellobj` of a shopkeeper without money: 90% of the worth, as credit.
    // C: shk.c sellobj
    pub(super) fn sell_for_credit(&mut self, mut sale: Sale, events: &mut Vec<GameEvent>) {
        let (offer, quan) = (sale.offer, self.arena.items[sale.obj].quantity);
        sale.offer = offer * 9 / 10 + i64::from(offer <= 1);
        if !sale.deliberate || self.hero_rooms.auto_credit {
            self.move_ctx.sell_response = b'y' as i8;
            self.settle_sale(&sale, true, events);
            return;
        }
        if self.move_ctx.sell_response == b'n' as i8 {
            self.settle_sale(&sale, false, events); // previously specified "quit"
            return;
        }
        let shk = self.shknam_cap(sale.shkp);
        say(events, &Messages::cannot_pay_you(&shk, self.locale));
        let unit = self.currency(sale.offer);
        self.quote_sale(&sale);
        let (prefix, suffix) = Messages::accept_credit(sale.offer, &unit, self.locale);
        let prompt = self.safe_qbuf_observe(
            &prefix,
            suffix,
            sale.obj,
            &objnam::doname,
            Some(&objnam::thesimpleoname),
            Messages::that_or_those(quan == 1, self.locale),
        );
        self.ask_sale(sale, prompt);
    }

    /// `sellobj` of a shopkeeper with `shkmoney`: all of it if the thing is worth more.
    // C: shk.c sellobj
    pub(super) fn sell_for_gold(
        &mut self,
        mut sale: Sale,
        (ltmp, cltmp): (i64, i64),
        shkmoney: i64,
        events: &mut Vec<GameEvent>,
    ) {
        let short_funds = sale.offer > shkmoney;
        sale.offer = sale.offer.min(shkmoney);
        // the response of the start of a game is 'a' (decl.c), which the field's 0 stands for
        // while nothing is dropped on purpose
        if self.move_ctx.sell_response != 0 || !sale.deliberate {
            let yes = self.move_ctx.sell_response != b'n' as i8;
            if yes {
                self.move_ctx.sell_response = b'y' as i8;
            }
            self.settle_sale(&sale, yes, events);
            return;
        }
        let mut yourc = 0;
        let mut partially = false;
        if self.has_contents(sale.obj) {
            // the items owned by the shopkeeper, and by you
            let shksc = self.count_contents(sale.obj, true, true, false, true);
            yourc = self.count_contents(sale.obj, true, true, true, true) - shksc;
            partially = shksc != 0 && yourc != 0;
        }
        sale.some_inside = ltmp == 0 && cltmp != 0 && partially;
        let item = &self.arena.items[sale.obj];
        let offer = Offer {
            gold: sale.offer,
            short_funds,
            items_in: (cltmp != 0 && ltmp == 0).then_some(yourc != 1),
            yours: !item.obj.unpaid,
            inside: match (cltmp != 0 && ltmp != 0, partially) {
                (false, _) => SoldInside::Nothing,
                (true, false) => SoldInside::Contents,
                (true, true) => SoldInside::Items(yourc != 1),
            },
            one: match ltmp {
                0 => yourc == 1,
                _ => item.quantity == 1 && cltmp == 0,
            },
        };
        self.quote_sale(&sale);
        let shk = self.shknam_cap(sale.shkp);
        let (prefix, suffix) = Messages::shk_offers(&shk, offer, self.locale);
        let prompt = self.safe_qbuf_observe(
            &prefix,
            &suffix,
            sale.obj,
            &objnam::xname,
            Some(&objnam::simpleonames),
            Messages::that_or_those(offer.one, self.locale),
        );
        self.ask_sale(sale, prompt);
    }

    /// `record_price_quote` of what is offered for one of them.
    fn quote_sale(&self, sale: &Sale) {
        let Some(otyp) = self.otyp(sale.obj) else {
            return;
        };
        let each = sale.offer / i64::from(self.arena.items[sale.obj].quantity.max(1));
        self.record_price_quote(i32::from(otyp.0), each as u64, false);
    }

    fn ask_sale(&mut self, sale: Sale, prompt: String) {
        self.pending = Some(PendingQuestion::Sell(SellQuestion {
            sale,
            prompt,
            spent: 0,
            stash: None,
        }));
    }

    /// `sellobj` after the answer: the object is sold for credit or gold, or it stays hers.
    // C: shk.c sellobj
    pub(crate) fn settle_sale(&mut self, sale: &Sale, yes: bool, events: &mut Vec<GameEvent>) {
        let Sale { shkp, obj, .. } = *sale;
        if yes && sale.credit {
            let had = self.eshk(shkp).is_some_and(|e| e.credit > 0);
            let deal = match sale.deliberate {
                true => Deal::Traded(had),
                false => Deal::RelinquishForCredit(had),
            };
            self.shk_names_obj(shkp, obj, deal, sale.offer, events);
            if let Some(eshkp) = self.eshk_mut(shkp) {
                eshkp.credit += sale.offer;
            }
        }
        if self.has_contents(obj) {
            self.dropped_container(obj, shkp, yes);
        }
        let stays_hers = !yes || !sale.credit && !sale.saleitem;
        let o = &mut self.arena.items[obj].obj;
        o.no_charge |= stays_hers && !o.unpaid;
        self.subfrombill(obj, shkp, events);
        if yes && !sale.credit {
            self.pay(-sale.offer, shkp, events);
            let deal = match (sale.deliberate, sale.some_inside) {
                (true, true) => Deal::SoldSomeInside,
                (true, false) => Deal::Sold,
                (false, _) => Deal::Relinquish,
            };
            self.shk_names_obj(shkp, obj, deal, sale.offer, events);
        }
    }
}

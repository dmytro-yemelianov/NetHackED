//! What the hero drops in a shop is for sale (card P2): C shk.c `sellobj_state`, `sellobj` and
//! `donate_gold`; the shopkeeper who catches a pick and the count of used-up objects; the
//! submodules hold the hero's death in a shop and the offer's question.

mod death;
mod offer;

use nethacked_arena::{ActorId, ItemId, BILLSZ};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, ItemClass};

use super::{SELL_DONTSELL, SELL_NORMAL};
use crate::events::GameEvent;
use crate::mtravel::RLOC_NOMSG;
use crate::props::effects::dist2;
use crate::question::Sale;
use crate::world::{say, SimulationWorld};

/// What `sellobj` finds a dropped object to be worth.
#[derive(Clone, Copy)]
struct Worth {
    /// `ltmp`: the price of the object, if the shopkeeper trades in it and it is hers.
    ltmp: i64,
    /// `cltmp`: of what it holds.
    cltmp: i64,
    /// `gltmp`: the gold it is or holds.
    gltmp: i64,
    container: bool,
    isgold: bool,
    saleitem: bool,
}

impl Worth {
    fn offer(&self) -> i64 {
        self.ltmp + self.cltmp
    }

    /// `cgold`: a container with gold in it.
    fn cgold(&self) -> bool {
        self.container && self.gltmp > 0
    }
}

impl SimulationWorld {
    /// C `donate_gold(gltmp, shkp, selling)`: gold dropped in a shop, or (`selling` false)
    /// kicked back into it, pays off her debt; the rest is credit.
    // C: shk.c donate_gold
    pub fn donate_gold(
        &mut self,
        gltmp: i64,
        shkp: ActorId,
        selling: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let locale = self.locale;
        let Some(eshkp) = self.eshk_mut(shkp) else {
            return;
        };
        if eshkp.debit >= gltmp {
            // you carry shop's gold
            eshkp.loan = (eshkp.loan - gltmp).max(0);
            eshkp.debit -= gltmp;
            say(events, Messages::debt_paid_off(eshkp.debit != 0, locale));
            return;
        }
        let delta = gltmp - eshkp.debit;
        eshkp.credit += delta;
        let (credit, owed) = (eshkp.credit, eshkp.debit != 0);
        if owed {
            (eshkp.debit, eshkp.loan) = (0, 0);
            say(events, Messages::debt_paid_off(false, locale));
        }
        let unit = self.currency(delta);
        let line = if credit == delta {
            Messages::credit_established(!selling, delta, &unit, locale)
        } else {
            let total = self.currency(credit);
            Messages::credit_added(!selling, (delta, &unit), (credit, &total), locale)
        };
        say(events, &line);
    }

    /// C `sellobj_state(deliberate)`: a thing dropped on purpose is asked about; what slips from
    /// her fingers the shopkeeper buys without asking.
    // C: shk.c sellobj_state
    pub fn sellobj_state(&mut self, deliberate: i32) {
        self.move_ctx.sell_response = match deliberate {
            SELL_NORMAL => b'a' as i8,
            _ => 0,
        };
        self.move_ctx.sell_how = deliberate as i8;
        self.hero_rooms.auto_credit = false;
    }

    /// C `sellobj(obj, x, y)`: `obj` landed at `at`, in the shop of a shopkeeper who may want
    /// it. An offer to be answered is `Sell` in `pending`; the caller then leaves what follows
    /// the sale to the answer.
    // C: shk.c sellobj
    pub fn sellobj(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        if self.hero_rooms.ushops[0] == 0 {
            return; // do cheapest exclusion test first
        }
        let room = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
        let Some(shkp) = self.shop_keeper(room).filter(|&s| self.inhishop(s)) else {
            return;
        };
        if !self.costly_spot(at) {
            return;
        }
        let container = self.has_contents(obj);
        let isgold = self.arena.items[obj].class == ItemClass::Coin;
        if self.arena.items[obj].obj.unpaid && !container && !isgold {
            self.sub_one_frombill(obj, Some(shkp));
            return;
        }
        let worth = self.worth_of(obj, shkp, (container, isgold));
        // you dropped something of your own - probably want to sell it
        self.rouse_shk(shkp, true, events); // wake up sleeping or paralyzed shk
        if self.shk_angry(shkp) {
            // they become shop-objects, no pay
            let shk = self.shknam_cap(shkp);
            let mute = (self.deaf() || self.muteshk(shkp)).then_some(shk.as_str());
            say(events, &Messages::thank_you_scum(mute, self.locale));
            self.subfrombill(obj, shkp, events);
            return;
        }
        let gold = isgold || worth.cgold();
        let dontsell = i32::from(self.move_ctx.sell_how) == SELL_DONTSELL;
        if !gold && (worth.offer() + worth.gltmp == 0 || dontsell) {
            self.nothing_to_sell(obj, shkp, worth, events);
        } else if self.eshk(shkp).is_some_and(|e| e.robbed != 0) {
            self.restock_robbed(obj, shkp, worth, events);
        } else if !gold || self.sell_gold(obj, shkp, worth, events) {
            self.sell_goods(obj, shkp, worth, events);
        }
    }

    /// `sellobj`'s prices of the object, of what it holds and of its gold.
    // C: shk.c sellobj
    fn worth_of(&mut self, obj: ItemId, shkp: ActorId, (container, isgold): (bool, bool)) -> Worth {
        let (mut cltmp, mut gltmp) = (0, 0);
        if container {
            // find the price of content before subfrombill
            cltmp = self.contained_cost(obj, shkp, 0, true, false);
            gltmp = self.contained_gold(obj, true);
        }
        let saleitem = self.saleable(shkp, obj);
        let hers = !isgold && !self.arena.items[obj].obj.unpaid && saleitem;
        Worth {
            ltmp: if hers { self.set_cost(obj, shkp) } else { 0 },
            cltmp,
            gltmp,
            container,
            isgold,
            saleitem,
        }
    }

    /// `sellobj`'s case of nothing to sell and no gold: the object stays hers.
    // C: shk.c sellobj
    fn nothing_to_sell(
        &mut self,
        obj: ItemId,
        shkp: ActorId,
        worth: Worth,
        events: &mut Vec<GameEvent>,
    ) {
        let unpaid = self.is_unpaid(obj);
        if worth.container {
            self.dropped_container(obj, shkp, false);
            self.no_charge_unless_unpaid(obj);
            if unpaid {
                self.subfrombill(obj, shkp, events);
            }
        } else {
            self.arena.items[obj].obj.no_charge = true;
        }
        let asked = i32::from(self.move_ctx.sell_how) != SELL_DONTSELL;
        if !unpaid && asked && !self.special_stock(obj, shkp, false, events) {
            let shk = self.shknam_cap(shkp);
            say(
                events,
                &Messages::shk_uninterested(&shk, false, self.locale),
            );
        }
    }

    /// `if (!obj->unpaid) obj->no_charge = 1;`
    fn no_charge_unless_unpaid(&mut self, obj: ItemId) {
        let o = &mut self.arena.items[obj].obj;
        o.no_charge |= !o.unpaid;
    }

    /// `sellobj` where a previous customer robbed the shop (bones): what she drops is a gift.
    /// C's `robbed -= offer < 0L` compares first, so the losses are forgotten whatever the gift.
    // not modelled: SetVoice (M8)
    // C: shk.c sellobj
    fn restock_robbed(
        &mut self,
        obj: ItemId,
        shkp: ActorId,
        worth: Worth,
        events: &mut Vec<GameEvent>,
    ) {
        if let Some(eshkp) = self.eshk_mut(shkp) {
            eshkp.robbed = 0;
        }
        let gift = worth.offer() != 0 || worth.isgold || worth.cgold();
        if gift && !self.deaf() && !self.muteshk(shkp) {
            say(events, Messages::thank_you_for_restock(self.locale));
        }
        self.subfrombill(obj, shkp, events);
    }

    /// `sellobj`'s gold, loose or in a container, which is credit: whether there is something
    /// else to sell.
    // C: shk.c sellobj
    fn sell_gold(
        &mut self,
        obj: ItemId,
        shkp: ActorId,
        worth: Worth,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let gltmp = match worth.cgold() {
            true => worth.gltmp,
            false => i64::from(self.arena.items[obj].quantity),
        };
        self.donate_gold(gltmp, shkp, true, events);
        if worth.offer() != 0 && i32::from(self.move_ctx.sell_how) != SELL_DONTSELL {
            return true;
        }
        if !worth.isgold {
            if worth.container {
                self.dropped_container(obj, shkp, false);
            }
            self.no_charge_unless_unpaid(obj);
            self.subfrombill(obj, shkp, events);
        }
        false
    }

    /// `sellobj` from the objects no shopkeeper buys on.
    // C: shk.c sellobj
    fn sell_goods(
        &mut self,
        obj: ItemId,
        shkp: ActorId,
        worth: Worth,
        events: &mut Vec<GameEvent>,
    ) {
        let billct = self.eshk(shkp).map_or(0, |e| e.bill.len());
        let item = &self.arena.items[obj];
        let candle = matches!(self.otyp(obj), Some(K::TALLOW_CANDLE | K::WAX_CANDLE));
        let used_candle = candle && item.obj.age < 20 * self.oc_cost(self.otyp(obj));
        if !(worth.saleitem || worth.container && worth.cltmp > 0)
            || billct == BILLSZ
            || matches!(item.class, ItemClass::Ball | ItemClass::Chain)
            || worth.offer() == 0
            || (item.class == ItemClass::Food && item.obj.oeaten != 0)
            || used_candle
        {
            let shk = self.shknam_cap(shkp);
            let line = Messages::shk_uninterested(&shk, worth.cgold(), self.locale);
            say(events, &line);
            if worth.container {
                self.dropped_container(obj, shkp, false);
            }
            self.arena.items[obj].obj.no_charge = true;
            return;
        }
        let shkmoney = self
            .findgold(shkp)
            .map_or(0, |o| i64::from(self.arena.items[o].quantity));
        let sale = Sale {
            shkp,
            obj,
            offer: worth.offer(),
            credit: shkmoney == 0,
            deliberate: i32::from(self.move_ctx.sell_how) != SELL_NORMAL,
            saleitem: worth.saleitem,
            some_inside: false,
        };
        if sale.credit {
            self.sell_for_credit(sale, events);
        } else {
            self.sell_for_gold(sale, (worth.ltmp, worth.cltmp), shkmoney, events);
        }
    }

    /// C `shkcatch(obj, x, y)`: a shopkeeper near `at` catches the pick `obj` thrown into his
    /// shop.
    // not modelled: SetVoice (M8)
    // C: shk.c shkcatch
    pub fn shkcatch(
        &mut self,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let shkp = self.shop_keeper(self.inside_shop(at))?;
        if !self.inhishop(shkp) || self.mon_helpless(shkp) {
            return None;
        }
        let shoproom = self.eshk(shkp).map_or(0, |e| e.shoproom);
        let in_shop =
            self.hero_rooms.ushops[0] == shoproom as u8 && self.inside_shop(self.hero_coord()) != 0;
        let post = self.arena.actors[shkp].coord;
        // if it is the shk's pos, you hit and anger him
        if in_shop || dist2(post, at) >= 3 || post == at {
            return None;
        }
        let moved = self.mnearto(shkp, at, true, RLOC_NOMSG, events) == 2;
        if moved && !self.deaf() && !self.muteshk(shkp) {
            say(events, Messages::out_of_my_way(self.locale));
        }
        if self.cansee(at) {
            let (shk, name) = (self.shknam_cap(shkp), self.xname_observe(obj));
            let reaches = self.arena.actors[shkp].coord != at;
            let the_obj = nethacked_i18n::grammar::the(&name);
            let line = Messages::shk_nimbly_catches(&shk, reaches, &the_obj, self.locale);
            say(events, &line);
            if !self.canspotmon(&self.arena.actors[shkp]) {
                self.map_invisible(at);
            }
        }
        self.subfrombill(obj, shkp, events);
        self.mpickobj(shkp, obj, events);
        Some(shkp)
    }

    /// `I` with a bill, `mode` 0: how many used-up objects it lists, a debt being one more.
    // not modelled: mode 1, the window of those objects (`Ix`), its `xprname` rows and total
    // (the interface, M8)
    // C: shk.c doinvbill
    pub fn doinvbill(&mut self, mode: i32) -> i32 {
        let shkp = self.shop_keeper(self.hero_rooms.ushops[0]);
        let Some(eshkp) = shkp
            .filter(|&s| self.inhishop(s))
            .and_then(|s| self.eshk(s))
        else {
            return 0;
        };
        if mode != 0 {
            return 0;
        }
        let part_used = |bp: &nethacked_arena::BillX| {
            self.bp_to_obj(bp)
                .is_some_and(|o| i64::from(self.arena.items[o].quantity) < bp.bquan)
        };
        let used = eshkp.bill.iter().filter(|&bp| bp.useup || part_used(bp));
        i32::from(eshkp.debit != 0) + used.count() as i32
    }
}

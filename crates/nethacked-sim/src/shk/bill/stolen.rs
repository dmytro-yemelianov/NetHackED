//! What the hero owes for goods taken out, and for gold: C shk.c
//! `stolen_container`, `stolen_value`, `check_credit`, `costly_gold`.

use nethacked_arena::{ActorId, ItemId};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, ItemClass};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `stolen_container(obj, shkp, price, ininv)`: `price` and what the
    /// contents of `obj` cost, taken off the bill.
    // C: shk.c stolen_container
    fn stolen_container(&mut self, obj: ItemId, shkp: ActorId, mut price: i64, ininv: bool) -> i64 {
        for otmp in self.arena.items_in_container(obj) {
            if self.arena.items[otmp].class == ItemClass::Coin {
                continue;
            }
            let mut billamt = 0;
            let shoproom = self.eshk(shkp).map_or(0, |e| e.shoproom as u8);
            if !self.billable(&mut Some(shkp), otmp, shoproom, true) {
                // billable() returns false for objects already on bill
                let Some(bp) = self.onbill(otmp, Some(shkp), false) else {
                    continue;
                };
                let entry = self.eshk(shkp).map(|e| e.bill[bp]).expect("an entry");
                billamt = entry.bquan * entry.price;
                self.sub_one_frombill(otmp, Some(shkp)); // avoid double billing
            }
            let o = &self.arena.items[otmp];
            if billamt != 0 {
                price += billamt;
            } else if if ininv {
                o.obj.unpaid
            } else {
                !o.obj.no_charge
            } {
                price += self.get_pricing_units(otmp) * self.get_cost(otmp, shkp);
            }
            if self.has_contents(otmp) {
                price = self.stolen_container(otmp, shkp, price, ininv);
            }
        }
        price
    }

    /// C `stolen_value(obj, x, y, peaceful, silent)`: what the hero owes
    /// for `obj`, taken out of the shop at `at`: debt to a peaceful
    /// shopkeeper, robbery otherwise.
    // C: shk.c stolen_value
    pub fn stolen_value(
        &mut self,
        obj: ItemId,
        at: Coord,
        peaceful: bool,
        silent: bool,
        events: &mut Vec<GameEvent>,
    ) -> i64 {
        let roomno = match self.find_objowner(obj, at) {
            Some(shkp) => self.eshk(shkp).map_or(0, |e| e.shoproom as u8),
            None => self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0),
        };
        // gather information for message(s) prior to manipulating bill
        let was_unpaid = self.arena.items[obj].obj.unpaid;
        let (mut c_count, mut u_count) = (0, 0);
        if self.has_contents(obj) {
            c_count = self.count_contents(obj, true, false, true, false);
            u_count = self.count_contents(obj, true, false, false, false);
        }
        let mut shkp = None;
        let mut billamt = 0;
        if !self.billable(&mut shkp, obj, roomno, true) {
            // things already on the bill yield a not-billable result
            let bp = self.onbill(obj, shkp, false);
            if let (Some(bp), Some(m)) = (bp, shkp) {
                let entry = self.eshk(m).map(|e| e.bill[bp]).expect("an entry");
                billamt = entry.bquan * entry.price;
                self.sub_one_frombill(obj, Some(m));
            }
            if bp.is_none() && u_count == 0 {
                return 0;
            }
        }
        let Some(shkp) = shkp else { return 0 };
        let value = self.stolen_sum(obj, shkp, billamt);
        if value == 0 {
            return 0;
        }
        if peaceful {
            let contents = (u_count != 0).then_some((was_unpaid, c_count > u_count));
            return self.stolen_debt(obj, shkp, value, silent, contents, events);
        }
        self.eshk_mut(shkp).expect("a shopkeeper").robbed += value;
        if !silent {
            if self.canseemon(&self.arena.actors[shkp]) {
                let plname = self.arena.actors[self.player_id].name.clone();
                let text = Messages::shk_booms_thief(&self.shknam_cap(shkp), &plname, self.locale);
                self.norep(events, &text);
            } else if !self.deaf() {
                self.norep(events, Messages::thief_scream(self.locale)); // Deaf-aware
            }
        }
        self.hot_pursuit(shkp, events);
        self.angry_guards(false, events);
        value
    }

    /// `stolen_value`'s sum: the bill's amount or the price of `obj`, its
    /// contents' and, out of the pack, its gold.
    // C: shk.c stolen_value
    fn stolen_sum(&mut self, obj: ItemId, shkp: ActorId, billamt: i64) -> i64 {
        let (mut value, mut gvalue) = (0, 0);
        if self.arena.items[obj].class == ItemClass::Coin {
            gvalue += i64::from(self.arena.items[obj].quantity);
        } else {
            if billamt != 0 {
                value += billamt;
            } else if !self.arena.items[obj].obj.no_charge {
                value += self.get_pricing_units(obj) * self.get_cost(obj, shkp);
            }
            if self.has_contents(obj) {
                let ininv = self.obj_carried(obj) || self.obj_free(obj);
                value += self.stolen_container(obj, shkp, 0, ininv);
                if !ininv {
                    gvalue += self.contained_gold(obj, true);
                }
            }
        }
        value + gvalue
    }

    /// `stolen_value` for a peaceful shopkeeper: the hero's credit pays
    /// what it can; the rest is debt (or robbery, if he is angry).
    // C: shk.c stolen_value
    fn stolen_debt(
        &mut self,
        obj: ItemId,
        shkp: ActorId,
        value: i64,
        silent: bool,
        contents: Option<(bool, bool)>,
        events: &mut Vec<GameEvent>,
    ) -> i64 {
        let credit_use = self.eshk(shkp).is_some_and(|e| e.credit != 0);
        let value = self.check_credit(value, shkp, events);
        // charges after the shopkeeper is angry go to robbed, not debit
        let angry = !self.arena.actors[shkp].is_peaceful;
        let eshk = self.eshk_mut(shkp).expect("a shopkeeper");
        match angry {
            true => eshk.robbed += value,
            false => eshk.debit += value,
        }
        if silent {
            return value;
        }
        let l = self.locale;
        let mut still = false;
        if credit_use {
            let credit = self.eshk(shkp).map_or(0, |e| e.credit);
            if credit != 0 {
                let unit = self.currency(credit);
                say(events, &Messages::credit_remaining(credit, &unit, l));
                return value;
            } else if value == 0 {
                say(events, Messages::no_credit_remaining(l));
                return 0;
            }
            still = true;
        }
        let unit = self.currency(value);
        let coin = self.arena.items[obj].class == ItemClass::Coin;
        let them = self.arena.items[obj].quantity > 1;
        let shk = self.shkname(shkp);
        let text = Messages::you_owe_for((still, &shk, value, &unit), contents, coin, them, l);
        say(events, &text);
        value
    }

    /// C `check_credit(tmp, shkp)`: the hero's credit pays what it can of
    /// `tmp`; what is left.
    // C: shk.c check_credit
    pub fn check_credit(
        &mut self,
        mut tmp: i64,
        shkp: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> i64 {
        let credit = self.eshk(shkp).map_or(0, |e| e.credit);
        if credit == 0 {
            // nothing to do; just 'return tmp;'
        } else if credit >= tmp {
            say(events, Messages::price_from_credit(false, self.locale));
            self.eshk_mut(shkp).expect("a shopkeeper").credit -= tmp;
            tmp = 0;
        } else {
            say(events, Messages::price_from_credit(true, self.locale));
            self.eshk_mut(shkp).expect("a shopkeeper").credit = 0;
            tmp -= credit;
        }
        tmp
    }

    /// C `costly_gold(x, y, amount, silent)`: the hero took `amount` of the
    /// shop's gold at `at`: it comes off her credit, or is a loan.
    // C: shk.c costly_gold
    pub fn costly_gold(
        &mut self,
        at: Coord,
        amount: i64,
        silent: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.costly_spot(at) {
            return;
        }
        let room = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
        let Some(shkp) = self.shop_keeper(room) else {
            return;
        };
        let l = self.locale;
        let (credit, debit) = self.eshk(shkp).map_or((0, 0), |e| (e.credit, e.debit));
        if credit >= amount {
            if !silent {
                if credit > amount {
                    let unit = self.currency(amount);
                    say(events, &Messages::credit_reduced(amount, &unit, l));
                } else {
                    say(events, Messages::credit_erased(l));
                }
            }
            self.eshk_mut(shkp).expect("a shopkeeper").credit -= amount;
            return;
        }
        let delta = amount - credit;
        if !silent {
            if credit != 0 {
                say(events, Messages::credit_erased(l));
            }
            let unit = self.currency(delta);
            match debit != 0 {
                true => say(events, &Messages::debt_increases(delta, &unit, l)),
                false => say(
                    events,
                    &Messages::you_owe(&self.shkname(shkp), delta, &unit, l),
                ),
            }
        }
        let eshk = self.eshk_mut(shkp).expect("a shopkeeper");
        eshk.debit += delta;
        eshk.loan += delta;
        eshk.credit = 0;
    }
}

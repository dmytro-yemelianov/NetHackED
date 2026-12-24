//! An object goes onto a bill: C shk.c `billable`, `addtobill`,
//! `add_one_tobill`, `add_to_billobjs`, `bill_box_content`, `splitbill`.

use nethacked_arena::{ActorId, BillX, ItemId, ItemLocation, BILLSZ};
use nethacked_i18n::{ForYou, Messages, PriceFor};
use nethacked_types::ItemClass;

use crate::events::GameEvent;
use crate::mkobj::kinds::is_pudding;
use crate::object_timers::ObjectTimerTarget;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `billable(&shkp, obj, roomno, reset_nocharge)`: the shopkeeper
    /// (`*shkpp`, else the keeper of room `roomno`, who is in his shop)
    /// thinks `obj` is his and it is not on his bill yet.
    // C: shk.c billable
    pub fn billable(
        &mut self,
        shkpp: &mut Option<ActorId>,
        obj: ItemId,
        roomno: u8,
        reset_nocharge: bool,
    ) -> bool {
        let mut shkp = *shkpp;
        if shkp.is_none() {
            if roomno == 0 {
                return false;
            }
            shkp = self.shop_keeper(roomno);
            if !shkp.is_some_and(|m| self.inhishop(m)) {
                return false;
            }
            *shkpp = shkp;
        }
        let Some(m) = shkp else { return false };
        let item = &self.arena.items[obj];
        // perhaps we threw it away earlier
        if self.onbill(obj, Some(m), false).is_some()
            || (item.class == ItemClass::Food && item.obj.oeaten != 0)
        {
            return false;
        }
        // outer container might be marked no_charge but still have contents
        // which should be charged for; clear no_charge when picking up
        if item.obj.no_charge {
            let class = item.class;
            if !self.has_contents(obj)
                || (self.contained_gold(obj, true) == 0
                    && self.contained_cost_of(obj, m, 0, false, !reset_nocharge) == 0)
            {
                shkp = None; // not billable
            }
            if reset_nocharge && shkp.is_none() && class != ItemClass::Coin {
                self.arena.items[obj].obj.no_charge = false;
                if self.has_contents(obj) {
                    self.picked_container(obj); // clear no_charge
                }
            }
        }
        shkp.is_some()
    }

    /// C `addtobill(obj, ininv, dummy, silent)`: the keeper of the hero's
    /// shop bills `obj` (and what is in it) and says its price.
    // C: shk.c addtobill
    pub fn addtobill(
        &mut self,
        obj: ItemId,
        ininv: bool,
        dummy: bool,
        silent: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let mut shkp = None;
        if !self.billable(&mut shkp, obj, self.hero_rooms.ushops[0], true) {
            return;
        }
        let Some(shkp) = shkp else { return };
        let at = self.get_obj_location(obj).unwrap_or(self.hero_coord());
        if self.arena.items[obj].class == ItemClass::Coin {
            let quan = i64::from(self.arena.items[obj].quantity);
            self.costly_gold(at, quan, silent, events);
            return;
        } else if self.eshk(shkp).map_or(0, |e| e.billct()) == BILLSZ {
            if !silent {
                say(events, Messages::got_that_for_free(self.locale));
            }
            return;
        }
        let container = self.has_contents(obj);
        let mut ltmp = 0;
        if !self.arena.items[obj].obj.no_charge {
            ltmp = self.get_cost(obj, shkp);
            if is_pudding(self.otyp(obj)) {
                ltmp *= self.get_pricing_units(obj);
            }
        }
        if self.arena.items[obj].obj.no_charge && !container {
            self.arena.items[obj].obj.no_charge = false;
            return;
        }
        let contentscount = if container {
            let Some(n) = self.bill_container(obj, shkp, (dummy, silent, at), &mut ltmp, events)
            else {
                return;
            };
            n
        } else {
            self.add_one_tobill(obj, dummy, shkp, events);
            0
        };
        self.addtobill_says(obj, shkp, (ininv, silent), ltmp, contentscount, events);
    }

    /// `addtobill`'s container: it and its contents go on the bill, and its
    /// gold on the debt. `None` when C returns there; else
    /// `count_unpaid(obj->cobj)`.
    // C: shk.c addtobill
    fn bill_container(
        &mut self,
        obj: ItemId,
        shkp: ActorId,
        (dummy, silent, at): (bool, bool, nethacked_types::Coord),
        ltmp: &mut i64,
        events: &mut Vec<GameEvent>,
    ) -> Option<i32> {
        let cltmp = self.contained_cost_of(obj, shkp, 0, false, false);
        let gltmp = self.contained_gold(obj, true);
        if *ltmp != 0 {
            self.add_one_tobill(obj, dummy, shkp, events);
        }
        if cltmp != 0 {
            self.bill_box_content(obj, dummy, shkp, events);
        }
        self.picked_container(obj); // reset contained obj->no_charge
        *ltmp += cltmp;
        if gltmp != 0 {
            self.costly_gold(at, gltmp, silent, events);
            if *ltmp == 0 {
                return None;
            }
        }
        self.arena.items[obj].obj.no_charge = false;
        Some(self.count_unpaid(&self.arena.items_in_container(obj)))
    }

    /// What `addtobill`'s shopkeeper says of the price `ltmp`.
    // C: shk.c addtobill
    fn addtobill_says(
        &mut self,
        obj: ItemId,
        shkp: ActorId,
        (ininv, silent): (bool, bool),
        ltmp: i64,
        contentscount: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let l = self.locale;
        let quan = self.arena.items[obj].quantity;
        let unpaid = self.arena.items[obj].obj.unpaid;
        if !self.deaf() && !self.muteshk(shkp) && !silent {
            if ltmp == 0 {
                let text =
                    Messages::has_no_interest(&self.shknam_cap(shkp), &self.the_xname(obj), l);
                say(events, &text);
                return;
            }
            if !ininv {
                let unit = self.currency(ltmp);
                let text = Messages::will_cost_you(&self.the_xname(obj), ltmp, &unit, quan > 1, l);
                say(events, &text);
                return;
            }
            let greet = self.for_you(shkp);
            let unit = self.currency(ltmp);
            let what = match (quan > 1, contentscount != 0 && !unpaid) {
                (true, _) => PriceFor::Per,
                (false, true) => PriceFor::ContentsOfThis,
                (false, false) => PriceFor::This,
            };
            self.arena.items[obj].quantity = 1; // fool xname() into giving singular
            let xname = self.xname(obj);
            self.arena.items[obj].quantity = quan;
            let and = contentscount != 0 && unpaid;
            say(
                events,
                &Messages::for_you(greet, (ltmp, &unit), what, &xname, and, l),
            );
        } else if !silent {
            if ltmp != 0 {
                let the_obj = self.the_xname(obj);
                let unit = self.currency(ltmp);
                let of = (
                    contentscount != 0 && !unpaid,
                    the_obj.as_str(),
                    contentscount != 0 && unpaid,
                );
                say(events, &Messages::list_price(of, ltmp, &unit, quan > 1, l));
            } else {
                say(
                    events,
                    &Messages::does_not_notice(&self.shknam_cap(shkp), l),
                );
            }
        }
    }

    /// `addtobill`'s "For you," (shk.c:3566-3572): "scum" to an angry
    /// shopkeeper, an honorific without his surcharge, else nothing.
    // C: shk.c addtobill
    fn for_you(&mut self, shkp: ActorId) -> ForYou {
        if !self.arena.actors[shkp].is_peaceful {
            ForYou::Scum
        } else if !self.eshk(shkp).is_some_and(|e| e.surcharge) {
            let (rank, address) = self.append_honorific();
            ForYou::Honored(rank, address)
        } else {
            ForYou::Plain
        }
    }

    /// C `add_one_tobill(obj, dummy, shkp)`: `obj` alone goes on `shkp`'s
    /// bill at `get_cost`'s price; a used-up (`dummy`) one goes to
    /// `billobjs`.
    // C: shk.c add_one_tobill
    pub(crate) fn add_one_tobill(
        &mut self,
        obj: ItemId,
        dummy: bool,
        shkp: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        let mut unbilled = false;
        if !self.billable(&mut Some(shkp), obj, self.hero_rooms.ushops[0], true) {
            unbilled = true; // shk doesn't want it
        } else if self.eshk(shkp).map_or(0, |e| e.billct()) == BILLSZ {
            say(events, Messages::got_that_for_free(self.locale));
            unbilled = true;
        }
        // don't leave an unmanaged object from bill_dummy_object hanging around
        if unbilled {
            if self.obj_free(obj) {
                self.dealloc_obj(obj);
            }
            return;
        }
        if dummy {
            // a dummy object must be inserted into the billobjs chain here
            self.add_to_billobjs(obj);
        }
        let mut price = self.get_cost(obj, shkp);
        if is_pudding(self.otyp(obj)) {
            // for globs, the amt charged for quan 1 depends on owt
            price *= self.get_pricing_units(obj);
            // remember the weight this glob had when it was added to bill
            self.arena.items[obj].obj.omid = Some(self.arena.items[obj].weight);
        }
        let otyp = self.otyp(obj).map_or(0, |k| i32::from(k.obj_index().0));
        let item = &mut self.arena.items[obj];
        let bp = BillX {
            bo_id: item.obj.o_id,
            useup: dummy,
            price,
            bquan: i64::from(item.quantity),
        };
        item.obj.unpaid = true;
        self.eshk_mut(shkp).expect("a shopkeeper").bill.push(bp);
        self.record_price_quote(otyp, price as u64, true);
    }

    /// C `add_to_billobjs(obj)`: the used-up `obj` stays on the bill, on
    /// `billobjs`, without its timers.
    // C: shk.c add_to_billobjs
    pub(crate) fn add_to_billobjs(&mut self, obj: ItemId) {
        self.cancel_object_timers(ObjectTimerTarget::Active(obj));
        self.arena.items[obj].location = ItemLocation::Limbo;
        self.level.billobjs.insert(0, obj);
        self.arena.items[obj].obj.bypass = false;
        // not modelled: in_use, which the engine has not (engine)
    }

    /// C `bill_box_content(obj, ininv, dummy, shkp)`: what is in `obj`
    /// goes on the bill, one by one.
    // C: shk.c bill_box_content
    fn bill_box_content(
        &mut self,
        obj: ItemId,
        dummy: bool,
        shkp: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        // not modelled: SchroedingersBox, whose cat the engine has not (M7)
        for otmp in self.arena.items_in_container(obj) {
            if self.arena.items[otmp].class == ItemClass::Coin {
                continue;
            }
            // the "top" box is added in addtobill()
            if !self.arena.items[otmp].obj.no_charge {
                self.add_one_tobill(otmp, dummy, shkp, events);
            }
            if self.has_contents(otmp) {
                self.bill_box_content(otmp, dummy, shkp, events);
            }
        }
    }

    /// C `splitbill(obj, otmp)`: `otmp`, split off `obj`, has its own entry
    /// on the bill at the same price.
    // C: shk.c splitbill
    pub(crate) fn splitbill(&mut self, obj: ItemId, otmp: ItemId) {
        let ushops = self.hero_rooms.ushops[0];
        let Some(shkp) = self.shop_keeper(ushops).filter(|&m| self.inhishop(m)) else {
            return; // impossible("splitbill: no resident shopkeeper??")
        };
        let Some(bp) = self.onbill(obj, Some(shkp), false) else {
            return; // impossible("splitbill: not on bill?")
        };
        let quan = i64::from(self.arena.items[otmp].quantity);
        let o_id = self.arena.items[otmp].obj.o_id;
        let eshk = self.eshk_mut(shkp).expect("a shopkeeper");
        eshk.bill[bp].bquan -= quan;
        if eshk.billct() == BILLSZ {
            self.arena.items[otmp].obj.unpaid = false;
        } else {
            let price = eshk.bill[bp].price;
            let entry = BillX {
                bo_id: o_id,
                bquan: quan,
                useup: false,
                price,
            };
            eshk.bill.push(entry);
        }
    }

    /// C `picked_container(obj)`: what is in `obj` loses `no_charge`.
    // C: shk.c picked_container
    pub fn picked_container(&mut self, obj: ItemId) {
        for otmp in self.arena.items_in_container(obj) {
            if self.arena.items[otmp].class == ItemClass::Coin {
                continue;
            }
            self.arena.items[otmp].obj.no_charge = false;
            if self.has_contents(otmp) {
                self.picked_container(otmp);
            }
        }
    }

    /// C `dropped_container(obj, shkp, sale)`: what is in `obj` and not
    /// the shop's or sold becomes `no_charge`.
    // C: shk.c dropped_container
    pub fn dropped_container(&mut self, obj: ItemId, shkp: ActorId, sale: bool) {
        for otmp in self.arena.items_in_container(obj) {
            if self.arena.items[otmp].class == ItemClass::Coin {
                continue;
            }
            if !(self.arena.items[otmp].obj.unpaid || (sale && self.saleable(shkp, otmp))) {
                self.arena.items[otmp].obj.no_charge = true;
            }
            if self.has_contents(otmp) {
                self.dropped_container(otmp, shkp, sale);
            }
        }
    }
}

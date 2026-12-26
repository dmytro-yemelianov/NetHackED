//! A billed object is used up, altered, merged or thrown: C shk.c
//! `obfree`, `delete_contents`, `globby_bill_fixup`, `use_unpaid_trapobj`,
//! `check_unpaid`; mkobj.c `bill_dummy_object`, `costly_alteration`;
//! dothrow.c `check_shop_obj`.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, ItemClass};

use crate::events::GameEvent;
use crate::mkobj::kinds::is_pudding;
use crate::shk::{COST_SINGLEOBJ, COST_UNBLSS, COST_UNCURS};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `obfree(obj, NULL)`: `obj` is gone; one on a bill stays there,
    /// used up, on `billobjs`.
    // C: shk.c obfree
    pub(crate) fn obfree(&mut self, obj: ItemId) {
        self.obfree_into(obj, None);
    }

    /// C `obfree(obj, merge)`: `obj` is gone, into `merge` if it merged:
    /// `merge` takes its place on the bill, or its dearer `o_id`.
    // C's `next_boulder` is an argument here (`moverock`), never on the object
    // C: shk.c obfree
    pub(crate) fn obfree_into(&mut self, obj: ItemId, merge: Option<ItemId>) {
        if self.leash_in_use(obj) {
            self.o_unleash(obj);
        }
        match self.arena.items[obj].class {
            ItemClass::Food => self.food_disappears(obj),
            ItemClass::Spellbook => self.book_disappears(obj),
            _ => {}
        }
        if self.has_contents(obj) {
            self.delete_contents(obj);
        }
        if self.otyp(obj).is_some_and(crate::identify::is_container) {
            self.maybe_reset_pick(Some(obj));
        }
        let mut shkp = None;
        if self.arena.items[obj].obj.unpaid {
            // look for a shopkeeper who owns this object
            shkp = self.bill_shk_of(obj);
        }
        // sanity check, in case obj is on bill but not marked 'unpaid'
        if shkp.is_none() {
            shkp = self.shop_keeper(self.hero_rooms.ushops[0]);
        }
        if let (Some(bp), Some(shkp)) = (self.onbill(obj, shkp, false), shkp) {
            let Some(merge) = merge else {
                self.bill_mut(shkp, bp).useup = true;
                self.arena.items[obj].obj.unpaid = false; // only for doinvbill
                self.glob_weighs_again(obj);
                self.add_to_billobjs(obj);
                return;
            };
            let Some(bpm) = self.onbill(merge, Some(shkp), false) else {
                // impossible("obfree: not on bill, ..."): C leaves obj free
                self.arena.set_location(obj, ItemLocation::Limbo);
                return;
            };
            // this was a merger
            let eshk = self.eshk_mut(shkp).expect("a shopkeeper");
            eshk.bill[bpm].bquan += eshk.bill[bp].bquan;
            eshk.bill.swap_remove(bp);
        } else if let Some(merge) = merge {
            // a merged-away stack with the higher price adjustment gives the
            // stack it joins its o_id
            let adjusted = |w: &Self, id: ItemId| {
                let item = &w.arena.items[id];
                w.oid_price_adjustment(item, item.obj.o_id)
            };
            if adjusted(self, obj) && !adjusted(self, merge) {
                self.arena.items[merge].obj.o_id = self.arena.items[obj].obj.o_id;
            }
        }
        if self.owornmask(obj).bits() != 0 {
            self.setnotworn(obj); // impossible("obfree: deleting worn obj")
        }
        self.dealloc_obj(obj);
        self.forget_rot_corpse_references(obj);
    }

    /// A used up glob gets back its original weight.
    // C: part of shk.c obfree
    fn glob_weighs_again(&mut self, obj: ItemId) {
        let glob = is_pudding(self.otyp(obj));
        let item = &mut self.arena.items[obj];
        if let Some(owt) = item.obj.omid.filter(|_| glob && item.weight == 0) {
            item.weight = owt;
        }
    }

    /// C `delete_contents(obj)`: what is in `obj` is gone.
    // C: shk.c delete_contents
    pub fn delete_contents(&mut self, obj: ItemId) {
        for curr in self.arena.items_in_container(obj) {
            self.arena.set_location(curr, ItemLocation::Limbo);
            self.obfree(curr);
        }
    }

    /// C `bill_dummy_object(otmp)`: a used-up copy of `otmp` takes its place
    /// on the bill; `otmp` itself is no charge.
    // not modelled: the copy's share of otmp's contents (C copies cobj): only
    // food, tools and potions used up by one get here, none that holds (M8)
    // C: mkobj.c bill_dummy_object
    pub fn bill_dummy_object(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let mut cost = 0;
        if self.arena.items[otmp].obj.unpaid {
            cost = self.unpaid_cost(otmp, COST_SINGLEOBJ);
            let shkp = self.shop_keeper(self.hero_rooms.ushops[0]);
            self.subfrombill_of(otmp, shkp);
        }
        let mut dummy = self.arena.items[otmp].clone();
        dummy.location = ItemLocation::Limbo;
        let dear = self.oid_price_adjustment(&dummy, dummy.obj.o_id);
        dummy.obj.o_id = self.nextoid(dear, &dummy);
        if matches!(self.otyp(otmp), Some(K::TALLOW_CANDLE | K::WAX_CANDLE)) {
            dummy.obj.lamplit = false;
        }
        dummy.obj.owornmask = 0; // dummy object is not worn
        let dummy = self.arena.spawn_item(dummy);
        self.copy_oextra(dummy, otmp);
        self.arena.items[dummy].obj.omid = None; // only one association with m_id
        self.addtobill(dummy, false, true, true, events);
        if cost != 0 && self.arena.items.get(dummy).is_some() {
            self.alter_cost(dummy, -cost);
        }
        // no_charge is only valid for some locations
        let item = &mut self.arena.items[otmp];
        item.obj.no_charge = matches!(
            item.location,
            ItemLocation::Floor(_) | ItemLocation::InContainer(_)
        );
        item.obj.unpaid = false;
    }

    /// C `check_unpaid(otmp)`: a normal use of the unpaid `otmp`'s charge.
    // C: shk.c check_unpaid
    pub fn check_unpaid(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        self.check_unpaid_usage(otmp, false, events); // normal item use
    }

    /// C `use_unpaid_trapobj(otmp, x, y)`: the shopkeeper bills a land mine
    /// or bear trap of his that the hero set.
    // C: shk.c use_unpaid_trapobj
    pub fn use_unpaid_trapobj(&mut self, otmp: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        if !self.arena.items[otmp].obj.unpaid {
            return;
        }
        if !self.deaf() {
            let shkp = self.find_objowner(otmp, at);
            if shkp.is_some_and(|m| !self.muteshk(m)) {
                say(events, Messages::set_it_buy_it(self.locale));
            }
        }
        self.bill_dummy_object(otmp, events);
    }

    /// C `costly_alteration(obj, alter_type)`: the hero spoiled the shop's
    /// `obj` (cancelled, drained, ...) and pays for it.
    // C: mkobj.c costly_alteration
    pub fn costly_alteration(&mut self, obj: ItemId, alter_type: i32, events: &mut Vec<GameEvent>) {
        let alter_type = if (0..20).contains(&alter_type) {
            alter_type
        } else {
            0
        };
        let mut objroom = 0;
        let mut at = self.hero_coord();
        let held = self.obj_carried(obj) || self.obj_free(obj);
        if held {
            if !self.arena.items[obj].obj.unpaid {
                return;
            }
        } else {
            at = self
                .obj_location_contained(obj)
                .unwrap_or(self.hero_coord());
            if !self.costly_spot(at) {
                return;
            }
            objroom = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
            // if no shop cares about it, we're done
            if !self.billable(&mut None, obj, objroom, false) {
                return;
            }
        }
        let many = self.arena.items[obj].quantity != 1;
        let learn_bknown = alter_type == COST_UNCURS || alter_type == COST_UNBLSS;
        let l = self.locale;
        if held {
            if learn_bknown {
                self.set_bknown(obj, true);
            }
            let name = self.simpleonames(obj);
            say(
                events,
                &Messages::alter_carried_pay(alter_type as usize, many, &name, l),
            );
            self.bill_dummy_object(obj, events);
        } else if matches!(self.arena.items[obj].location, ItemLocation::Floor(_)) {
            if learn_bknown {
                self.arena.items[obj].obj.bknown = true; // ok to bypass set_bknown()
            }
            let hero = self.hero_coord();
            if self.costly_spot(hero) && objroom == self.hero_rooms.ushops[0] {
                say(
                    events,
                    &Messages::alter_floor_pay(alter_type as usize, many, l),
                );
                self.bill_dummy_object(obj, events);
            } else {
                self.stolen_value(obj, at, false, false, events);
            }
        }
    }

    /// `throwit_mon_hit`'s shopkeeper at `at`, whom a hero outside of every
    /// shop, or of the one he stands in, struck: he comes after her.
    // C: dothrow.c throwit_mon_hit
    pub(crate) fn shk_struck_outside(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let Some(mon) = self.m_at(at).filter(|&m| self.arena.actors[m].mon.isshk) else {
            return;
        };
        let (coord, shop) = (self.arena.actors[mon].coord, self.hero_rooms.ushops[0]);
        if self.inside_shop(self.hero_coord()) == 0
            || !crate::shk::has_room(&self.in_rooms(coord, SHOPBASE), shop)
        {
            self.hot_pursuit(mon, events);
        }
    }

    /// C `check_shop_obj(obj, x, y, broken)`: the hero's missile `obj`
    /// landed at `at`: out of the shop it is stolen; back in, it is off the
    /// bill or for sale.
    // C: dothrow.c check_shop_obj
    pub fn check_shop_obj(
        &mut self,
        obj: ItemId,
        at: Coord,
        broken: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let ushops = self.hero_rooms.ushops[0];
        let Some(shkp) = self.shop_keeper(ushops) else {
            return;
        };
        let costly_xy = self.costly_spot(at);
        let oshops = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
        if broken || !costly_xy || oshops != ushops {
            // thrown out of a shop or into a different shop
            if self.is_unpaid(obj) {
                let peaceful = self.arena.actors[shkp].is_peaceful;
                self.stolen_value(obj, self.hero_coord(), peaceful, false, events);
            }
            if broken {
                self.arena.items[obj].obj.no_charge = true;
            }
        } else if costly_xy && (oshops == ushops || oshops == self.hero_rooms.ushops0[0]) {
            // ushops0: in case we threw while levitating and recoiled out
            if self.is_unpaid(obj) {
                let gtg = match self.has_contents(obj) {
                    true => self.contained_gold(obj, true),
                    false => 0,
                };
                self.subfrombill(obj, shkp, events);
                if gtg > 0 {
                    self.donate_gold(gtg, shkp, true, events);
                }
            } else if at != self.arena.actors[shkp].coord {
                self.sellobj(obj, at, events);
            }
        }
    }

    /// The `ActorId` of a shopkeeper, for the glob's bill.
    fn shk_of_glob(&mut self, absorber: ItemId, absorbed: ItemId) -> Option<ActorId> {
        let floor = match self.arena.items[absorber].location {
            ItemLocation::Floor(at) => Some(at),
            _ => None,
        };
        let mut shkp = None;
        if self.arena.items[absorber].obj.unpaid {
            shkp = self.bill_shk_of(absorber);
        } else if self.arena.items[absorbed].obj.unpaid && self.obj_free(absorbed) {
            if let Some(at) = floor.filter(|&at| self.costly_spot(at)) {
                let room = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
                shkp = self.shop_keeper(room);
            }
        }
        shkp.or_else(|| self.shop_keeper(self.hero_rooms.ushops[0]))
    }

    /// C `globby_bill_fixup(obj_absorber, obj_absorbed)`: the bill after
    /// one glob absorbed another.
    // C: shk.c globby_bill_fixup
    pub fn globby_bill_fixup(
        &mut self,
        obj_absorber: ItemId,
        obj_absorbed: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(shkp) = self.shk_of_glob(obj_absorber, obj_absorbed) else {
            return;
        };
        let bp_absorber = self.onbill(obj_absorber, Some(shkp), false);
        let bp = self.onbill(obj_absorbed, Some(shkp), false);
        let shoproom = self.eshk(shkp).map_or(0, |e| e.shoproom as u8);
        let per_unit_cost = self.set_cost(obj_absorbed, shkp);
        let no_charge = self.arena.items[obj_absorber].obj.no_charge;
        // Scenario 1. Shop-owned glob absorbing into shop-owned glob
        if let Some(bp) = bp
            .filter(|_| !no_charge || self.billable(&mut Some(shkp), obj_absorber, shoproom, false))
        {
            let eshk = self.eshk_mut(shkp).expect("a shopkeeper");
            let amount = eshk.bill[bp].price;
            let last = eshk.bill.len() - 1;
            eshk.bill.swap_remove(bp);
            self.clear_unpaid_obj(shkp, obj_absorbed);
            // C adds to the old last slot, beyond the bill, if that was it
            if let Some(bpa) = bp_absorber.filter(|&b| b != last) {
                self.bill_mut(shkp, bpa).price += amount;
            }
            return;
        }
        // Scenario 2. Player-owned glob absorbing into shop-owned glob
        if bp_absorber.is_none() && bp.is_none() && !no_charge {
            let amount = self.get_pricing_units(obj_absorbed) * per_unit_cost;
            if self.saleable(shkp, obj_absorbed) {
                self.glob_donated(shkp, obj_absorbed, amount, events);
            }
            return;
        } else if let Some(bpa) = bp_absorber {
            let units = self.get_pricing_units(obj_absorbed);
            self.bill_mut(shkp, bpa).price += per_unit_cost * units;
            return;
        }
        // Scenario 3. shop_owned glob merging into player_owned glob
        let floor = match self.arena.items[obj_absorber].location {
            ItemLocation::Floor(at) => Some(at),
            _ => None,
        };
        let outside = floor.is_some_and(|at| !self.costly_spot(at));
        if let Some(bp) = bp.filter(|_| no_charge || outside) {
            let amount = self.bill_mut(shkp, bp).price;
            self.bill_dummy_object(obj_absorbed, events);
            // not modelled: SetVoice (M8)
            let unit = self.currency(amount);
            let glob = self.glob_typename(obj_absorbed);
            let angry = self.shk_angry(shkp);
            let line = Messages::owe_for_glob(amount, &unit, &glob, angry, self.locale);
            say(events, &line);
        }
        // Scenario 4. player_owned glob merging into player_owned glob
    }

    /// `globby_bill_fixup`'s donated glob: its worth pays the debt (and
    /// the loan), the rest is credit.
    // C: shk.c globby_bill_fixup
    fn glob_donated(
        &mut self,
        shkp: ActorId,
        obj_absorbed: ItemId,
        amount: i64,
        events: &mut Vec<GameEvent>,
    ) {
        let (glob, loc) = (self.glob_typename(obj_absorbed), self.locale);
        let eshk = self.eshk_mut(shkp).expect("a shopkeeper");
        if eshk.debit >= amount {
            if eshk.loan != 0 {
                // you carry shop's gold
                eshk.loan = if eshk.loan >= amount {
                    eshk.loan - amount
                } else {
                    0
                };
            }
            eshk.debit -= amount;
            let partly = eshk.debit != 0;
            say(events, &Messages::glob_pays_debt(&glob, partly, loc));
        } else {
            let delta = amount - eshk.debit;
            eshk.credit += delta;
            if eshk.debit != 0 {
                (eshk.debit, eshk.loan) = (0, 0);
                say(events, Messages::glob_debt_paid(loc));
            }
            let credit = eshk.credit;
            let unit = self.currency(delta);
            let line = if credit == delta {
                Messages::glob_credit(&glob, delta, &unit, None, loc)
            } else {
                let total = self.currency(credit);
                Messages::glob_credit(&glob, delta, &unit, Some((credit, &total)), loc)
            };
            say(events, &line);
        }
    }

    /// C `obj_typename(obj->otyp)`.
    fn glob_typename(&self, obj: ItemId) -> String {
        let idx = self.obj_idx(obj);
        idx.map_or_else(String::new, |i| self.obj_typename(i))
    }
}

//! An object leaves a bill, and what is unpaid costs: C shk.c
//! `sub_one_frombill`, `subfrombill`, `contained_cost`, `unpaid_cost`.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_types::ItemClass;

use crate::events::GameEvent;
use crate::shk::{COST_CONTENTS, COST_SINGLEOBJ};
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `sub_one_frombill(obj, shkp)`: `obj` leaves `shkp`'s bill; what
    /// of its entry is not `obj` stays on it as a used-up object.
    // C: shk.c sub_one_frombill
    pub(crate) fn sub_one_frombill(&mut self, obj: ItemId, shkp: Option<ActorId>) {
        let Some((shkp, bp)) = shkp.and_then(|m| Some((m, self.onbill(obj, Some(m), false)?)))
        else {
            // impossible("sub_one_frombill: unpaid object not on bill")
            self.arena.items[obj].obj.unpaid = false;
            return;
        };
        self.arena.items[obj].obj.unpaid = false;
        let quan = i64::from(self.arena.items[obj].quantity);
        let bquan = self.eshk(shkp).map_or(0, |e| e.bill[bp].bquan);
        if bquan > quan {
            let mut otmp = self.arena.items[obj].clone();
            otmp.obj.o_id = self.next_ident(); // svc.context.ident++
            otmp.location = ItemLocation::Limbo;
            otmp.quantity = u32::try_from(bquan - quan).unwrap_or(u32::MAX);
            otmp.weight = 0; // superfluous
            otmp.obj.owornmask = 0;
            let o_id = otmp.obj.o_id;
            let otmp = self.arena.spawn_item(otmp);
            let entry = self.bill_mut(shkp, bp);
            entry.bo_id = o_id;
            entry.bquan -= quan;
            entry.useup = true;
            self.add_to_billobjs(otmp);
            return;
        }
        self.eshk_mut(shkp)
            .expect("a shopkeeper")
            .bill
            .swap_remove(bp);
    }

    /// C `subfrombill(obj, shkp)`: `obj` and what is in it leave the bill.
    // C: shk.c subfrombill
    #[allow(clippy::ptr_arg)] // C's `events` vector, kept where nothing is said yet
    pub fn subfrombill(&mut self, obj: ItemId, shkp: ActorId, _events: &mut Vec<GameEvent>) {
        self.subfrombill_of(obj, Some(shkp));
    }

    /// C `subfrombill(obj, shkp)` with C's null `shkp` too
    /// (`bill_dummy_object` outside a shop).
    // C: shk.c subfrombill
    pub(crate) fn subfrombill_of(&mut self, obj: ItemId, shkp: Option<ActorId>) {
        self.sub_one_frombill(obj, shkp);
        if !self.has_contents(obj) {
            return;
        }
        for otmp in self.arena.items_in_container(obj) {
            if self.arena.items[otmp].class == ItemClass::Coin {
                continue;
            }
            if self.has_contents(otmp) {
                self.subfrombill_of(otmp, shkp);
            } else {
                self.sub_one_frombill(otmp, shkp);
            }
        }
    }

    /// C `contained_cost(obj, shkp, price, usell, unpaid_only)`.
    // C: shk.c contained_cost
    pub fn contained_cost(
        &mut self,
        obj: ItemId,
        shkp: ActorId,
        price: i64,
        usell: bool,
        unpaid_only: bool,
    ) -> i64 {
        self.contained_cost_of(obj, shkp, price, usell, unpaid_only)
    }

    /// C `contained_cost(obj, shkp, price, usell, unpaid_only)`: `price`
    /// and what `shkp` asks (or, `usell`, pays) for the contents of `obj`.
    // C: shk.c contained_cost
    pub(crate) fn contained_cost_of(
        &self,
        obj: ItemId,
        shkp: ActorId,
        mut price: i64,
        usell: bool,
        unpaid_only: bool,
    ) -> i64 {
        let top = self.top_container(obj);
        // pick_obj() adds an object to the bill as if it were still on the floor
        let free = self.obj_free(top);
        let on_floor = matches!(self.arena.items[top].location, ItemLocation::Floor(_)) || free;
        let at = match free {
            true => None,
            false => self.get_obj_location(top),
        };
        let at = at.unwrap_or(self.hero_coord());
        let shk = self.eshk(shkp).map(|e| e.shk);
        let freespot = on_floor && shk.is_some_and(|s| (s.x, s.y) == (at.x as i16, at.y as i16));
        // price of contained objects; "top" container handled by caller
        for otmp in self.arena.items_in_container(obj) {
            let o = &self.arena.items[otmp];
            if o.class == ItemClass::Coin {
                continue;
            }
            if usell {
                if self.saleable(shkp, otmp)
                    && !o.obj.unpaid
                    && o.class != ItemClass::Ball
                    && !(o.class == ItemClass::Food && o.obj.oeaten != 0)
                    && !self.partly_used_candle(otmp)
                {
                    price += self.set_cost(otmp, shkp);
                }
            } else if match on_floor {
                // no_charge is only set for floor items inside the shop proper;
                // items on freespot are implicitly 'no charge'
                true => !o.obj.no_charge && !freespot,
                false => o.obj.unpaid || !unpaid_only,
            } {
                price += self.get_cost(otmp, shkp) * self.get_pricing_units(otmp);
            }
            if self.has_contents(otmp) {
                price = self.contained_cost_of(otmp, shkp, price, usell, unpaid_only);
            }
        }
        price
    }

    /// C `unpaid_cost(unp_obj, cost_type)`: what the unpaid `unp_obj` costs,
    /// one (`COST_SINGLEOBJ`) or all of it, with its contents
    /// (`COST_CONTENTS`).
    // C: shk.c unpaid_cost
    pub fn unpaid_cost(&self, unp_obj: ItemId, cost_type: u8) -> i64 {
        let mut amt = 0;
        for &shop in self.hero_rooms.ushops.iter().take_while(|&&s| s != 0) {
            let Some(shkp) = self.resident_shk(shop) else {
                continue;
            };
            let bp = self.onbill(unp_obj, Some(shkp), true);
            if let Some(bp) = bp {
                amt = self.eshk(shkp).map_or(0, |e| e.bill[bp].price);
                if cost_type != COST_SINGLEOBJ {
                    // use quan rather than get_pricing_units: glob weight
                    // should already be factored into bp->price
                    amt *= i64::from(self.arena.items[unp_obj].quantity);
                }
            }
            if cost_type == COST_CONTENTS && self.has_contents(unp_obj) {
                amt = self.contained_cost_of(unp_obj, shkp, amt, false, true);
            }
            if bp.is_some() || (!self.arena.items[unp_obj].obj.unpaid && amt != 0) {
                break;
            }
        }
        // impossible("unpaid_cost: object wasn't on any bill.") if it is unpaid
        amt
    }
}

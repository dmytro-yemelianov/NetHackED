//! A bill is settled: C shk.c `setpaid`, `clear_unpaid_obj`,
//! `clear_unpaid`, `clear_no_charge_obj`, `clear_no_charge`,
//! `clear_no_charge_pets`; and `special_stock`, what a shop will not buy.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::{
    rtype::{CANDLESHOP, SHOPBASE},
    ROOMOFFSET,
};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::shk::keeper::Pronoun;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `setpaid(shkp)`: the hero paid, left the shop or the shopkeeper
    /// died: nothing is unpaid or no charge, the used-up objects are gone
    /// and the bill, credit, debit and loan are nought.
    // C: shk.c setpaid
    #[allow(clippy::ptr_arg)] // C's `events` vector, kept where nothing is said yet
    pub fn setpaid(&mut self, shkp: ActorId, _events: &mut Vec<GameEvent>) {
        self.clear_unpaid(shkp, &self.invent());
        let fobj: Vec<ItemId> = self.fobj().into_iter().map(|(o, _)| o).collect();
        self.clear_unpaid(shkp, &fobj);
        let buried: Vec<ItemId> = self.buriedobjlist().into_iter().map(|(o, _)| o).collect();
        self.clear_unpaid(shkp, &buried);
        if let Some(thrown) = self.attack.thrownobj {
            self.clear_unpaid_obj(shkp, thrown);
        }
        if let Some(kicked) = self.attack.kickedobj {
            self.clear_unpaid_obj(shkp, kicked);
        }
        for mtmp in self.fmon() {
            let minvent = self.arena.items_carried_by(mtmp);
            self.clear_unpaid(shkp, &minvent);
        }
        let away: Vec<ItemId> = (self.migrating.iter())
            .flat_map(|m| m.pack.clone())
            .collect();
        self.clear_unpaid(shkp, &away);
        // clear obj->no_charge for all obj in shkp's shop
        let fobj: Vec<ItemId> = self.fobj().into_iter().map(|(o, _)| o).collect();
        self.clear_no_charge_of(Some(shkp), &fobj);
        self.clear_no_charge_of(Some(shkp), &buried);
        for obj in std::mem::take(&mut self.level.billobjs) {
            self.dealloc_obj(obj);
        }
        if let Some(eshk) = self.eshk_mut(shkp) {
            eshk.bill.clear();
            (eshk.credit, eshk.debit, eshk.loan) = (0, 0, 0);
        }
    }

    /// C `clear_unpaid_obj(shkp, otmp)`: `otmp` and what is in it, if on
    /// `shkp`'s bill, are no longer unpaid.
    // C: shk.c clear_unpaid_obj
    pub(super) fn clear_unpaid_obj(&mut self, shkp: ActorId, otmp: ItemId) {
        if self.has_contents(otmp) {
            self.clear_unpaid(shkp, &self.arena.items_in_container(otmp));
        }
        if self.onbill(otmp, Some(shkp), true).is_some() {
            self.arena.items[otmp].obj.unpaid = false;
        }
    }

    /// C `clear_unpaid(shkp, list)`.
    // C: shk.c clear_unpaid
    fn clear_unpaid(&mut self, shkp: ActorId, list: &[ItemId]) {
        for &obj in list {
            self.clear_unpaid_obj(shkp, obj);
        }
    }

    /// C `clear_no_charge_obj(shkp, otmp)`: `otmp` and what is in it lose
    /// `no_charge` unless they lie in a rival's tended shop.
    // C: shk.c clear_no_charge_obj
    fn clear_no_charge_obj(&mut self, shkp: Option<ActorId>, otmp: ItemId) {
        if self.has_contents(otmp) {
            self.clear_no_charge_of(shkp, &self.arena.items_in_container(otmp));
        }
        if !self.arena.items[otmp].obj.no_charge {
            return;
        }
        let placed = matches!(
            self.arena.items[otmp].location,
            ItemLocation::Floor(_) | ItemLocation::InContainer(_)
        );
        let at = placed.then(|| self.obj_location_contained(otmp)).flatten();
        let rno = at.map_or(0, |c| self.level.roomno(c));
        let room = (rno >= ROOMOFFSET).then(|| self.svr_room(usize::from(rno - ROOMOFFSET)));
        let room = room.flatten();
        let shop = room.filter(|r| r.rtype >= SHOPBASE);
        let rm_shkp = shop.and_then(|r| r.resident);
        if shkp.is_none() || rm_shkp.is_none() || rm_shkp == shkp {
            self.arena.items[otmp].obj.no_charge = false;
        }
    }

    /// C `clear_no_charge(shkp, list)`.
    // C: shk.c clear_no_charge
    pub fn clear_no_charge(&mut self, shkp: ActorId, list: &[ItemId]) {
        self.clear_no_charge_of(Some(shkp), list);
    }

    /// C `clear_no_charge(shkp, list)` with C's null `shkp` too: clear
    /// regardless of shop.
    // C: shk.c clear_no_charge
    pub(crate) fn clear_no_charge_of(&mut self, shkp: Option<ActorId>, list: &[ItemId]) {
        for &obj in list {
            self.clear_no_charge_obj(shkp, obj);
        }
    }

    /// C `clear_no_charge_pets(shkp)`: the pets' things of `shkp`'s shop
    /// lose `no_charge`.
    // C: shk.c clear_no_charge_pets
    pub fn clear_no_charge_pets(&mut self, shkp: ActorId) {
        for mtmp in self.fmon() {
            let minvent = self.arena.items_carried_by(mtmp);
            if self.arena.actors[mtmp].is_tame && !minvent.is_empty() {
                self.clear_no_charge(shkp, &minvent);
            }
        }
    }

    /// C `special_stock(obj, shkp, quietly)`: the lighting shop will not
    /// buy the Candelabrum of Invocation; until the invocation Izchak says why.
    // C: shk.c special_stock
    pub fn special_stock(
        &mut self,
        obj: ItemId,
        shkp: ActorId,
        quietly: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let shoptype = self.eshk(shkp).map_or(0, |e| e.shoptype);
        if shoptype != i32::from(CANDLESHOP) || self.otyp(obj) != Some(K::CANDELABRUM_OF_INVOCATION)
        {
            return false;
        }
        if quietly {
            return true;
        }
        let (l, spe) = (self.locale, i32::from(self.arena.items[obj].enchantment));
        let mute = self.deaf() || self.muteshk(shkp);
        if self.is_izchak(shkp, true) && !self.plight.uevent.invoked {
            if mute {
                say(
                    events,
                    &Messages::seems_horrified_to_sell(&self.shknam_cap(shkp), spe >= 7, l),
                );
            } else {
                say(events, Messages::hang_onto_that(l));
                if spe < 7 {
                    say(events, &Messages::need_candles(7 - spe, spe > 0, l));
                }
            }
        } else if !mute {
            say(events, Messages::wont_stock_that(l));
        } else {
            let his = self.noit_pronoun(shkp, Pronoun::His);
            let head = self.body_part(shkp, Part::Head);
            say(
                events,
                &Messages::shakes_in_refusal(&self.shknam_cap(shkp), his, head, l),
            );
        }
        true
    }
}

//! The shop bill (card B1): C shk.c's `ESHK(shkp)->bill`, an object's
//! `unpaid` and `no_charge`, and `gb.billobjs`, the used-up objects still on
//! a bill (the level's `billobjs`, in `ItemLocation::Limbo`).

mod add;
mod paid;
mod stolen;
mod sub;
mod useup;

use nethacked_arena::{ActorId, BillX, Eshk, ItemId, ItemLocation};
use nethacked_data::mondata::{is_elf, is_human, is_vampire};
use nethacked_data::RaceId;
use nethacked_i18n::Honorific;

use super::query::after;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `is_unpaid(obj)`: `obj` or something in it belongs to a shop.
    // C: shk.c is_unpaid
    pub fn is_unpaid(&self, obj: ItemId) -> bool {
        let Some(item) = self.arena.items.get(obj) else {
            return false; // gone: nothing of it is on a bill
        };
        item.obj.unpaid
            || (self.has_contents(obj)
                && self.count_unpaid(&self.arena.items_in_container(obj)) != 0)
    }

    /// C `count_unpaid(list)`: the unpaid objects of `list` and of the
    /// containers in it.
    // C: invent.c count_unpaid
    pub fn count_unpaid(&self, list: &[ItemId]) -> i32 {
        let mut count = 0;
        for &obj in list {
            if self.arena.items[obj].obj.unpaid {
                count += 1;
            }
            if self.has_contents(obj) {
                count += self.count_unpaid(&self.arena.items_in_container(obj));
            }
        }
        count
    }

    /// C `addupbill(shkp)`: what `shkp`'s bill comes to.
    // C: shk.c addupbill
    pub fn addupbill(&self, shkp: ActorId) -> i64 {
        let bill = self.eshk(shkp).map_or(&[][..], |e| &e.bill[..]);
        bill.iter().map(|bp| bp.price * bp.bquan).sum()
    }

    /// `ESHK(shkp)`, to change.
    pub(crate) fn eshk_mut(&mut self, shkp: ActorId) -> Option<&mut Eshk> {
        self.arena.actors[shkp].mon.eshk.as_deref_mut()
    }

    /// The entry `bp` of `shkp`'s bill, to change.
    pub(crate) fn bill_mut(&mut self, shkp: ActorId, bp: usize) -> &mut BillX {
        &mut self.eshk_mut(shkp).expect("a bill's shopkeeper").bill[bp]
    }

    /// C's walk `for (shkp = next_shkp(fmon, TRUE); shkp; shkp =
    /// next_shkp(shkp->nmon, TRUE)) if (onbill(obj, shkp, TRUE)) break;`:
    /// the shopkeeper whose bill has `obj`.
    // C: shk.c obfree
    pub(crate) fn bill_shk_of(&mut self, obj: ItemId) -> Option<ActorId> {
        let fmon = self.fmon();
        let mut chain: &[ActorId] = &fmon;
        while let Some(shkp) = self.next_shkp(chain, true) {
            if self.onbill(obj, Some(shkp), true).is_some() {
                return Some(shkp);
            }
            chain = after(chain, shkp);
        }
        None
    }

    /// Every shopkeeper with a bill, as C's walk of `next_shkp(..., TRUE)`
    /// to its end finds them.
    // C: shk.c gem_learned
    pub(crate) fn shks_with_bill(&mut self) -> Vec<ActorId> {
        let fmon = self.fmon();
        let mut chain: &[ActorId] = &fmon;
        let mut out = Vec::new();
        while let Some(shkp) = self.next_shkp(chain, true) {
            out.push(shkp);
            chain = after(chain, shkp);
        }
        out
    }

    /// C `same_price(obj1, obj2)`: two unpaid objects of one type are on the
    /// bill of one shopkeeper at one price.
    // not modelled: next_shkp's rile_shk of an angry shopkeeper, which a
    // merge test behind `&self` cannot do (M7)
    // C: shk.c same_price
    pub(crate) fn same_price(&self, obj1: ItemId, obj2: ItemId) -> bool {
        let shks = self.fmon().into_iter().filter(|&m| {
            !self.deadmonster(m)
                && self.arena.actors[m].mon.isshk
                && self.eshk(m).is_some_and(|e| e.billct() > 0)
        });
        let shks: Vec<ActorId> = shks.collect();
        let on = |obj| {
            shks.iter()
                .find_map(|&m| self.onbill(obj, Some(m), true).map(|bp| (m, bp)))
        };
        let (Some((shkp1, bp1)), Some((shkp2, bp2))) = (on(obj1), on(obj2)) else {
            return false; // impossible("same_price: object wasn't on any bill!")
        };
        let price = |m, bp: usize| self.eshk(m).map(|e| e.bill[bp].price);
        shkp1 == shkp2 && price(shkp1, bp1) == price(shkp2, bp2)
    }

    /// C `bp_to_obj(bp)`: the object of a bill's entry, used up or not.
    // C: shk.c bp_to_obj
    pub fn bp_to_obj(&self, bp: &BillX) -> Option<ItemId> {
        if bp.useup {
            self.o_on(bp.bo_id, &self.level.billobjs)
        } else {
            self.find_oid(bp.bo_id)
        }
    }

    /// C `find_oid(id)`: the object numbered `id` anywhere but on
    /// `billobjs`: the pack, the floor, the monsters' inventories.
    // C: shk.c find_oid
    pub fn find_oid(&self, id: u32) -> Option<ItemId> {
        if let Some(obj) = self.o_on(id, &self.invent()) {
            return Some(obj);
        }
        let fobj: Vec<ItemId> = self.fobj().into_iter().map(|(o, _)| o).collect();
        if let Some(obj) = self.o_on(id, &fobj) {
            return Some(obj);
        }
        let buried: Vec<ItemId> = self.buriedobjlist().into_iter().map(|(o, _)| o).collect();
        if let Some(obj) = self.o_on(id, &buried) {
            return Some(obj);
        }
        let away = self.carry.migrating_objs.iter().map(|m| m.item);
        if let Some(obj) = self.o_on(id, &away.collect::<Vec<_>>()) {
            return Some(obj);
        }
        // not modelled: the packs of the monsters on their way to another
        // level (`migrating_mons`, `mydogs`), kept as records (M6c)
        for mon in self.fmon() {
            let minvent = self.arena.items_carried_by(mon);
            if let Some(obj) = self.o_on(id, &minvent) {
                return Some(obj);
            }
        }
        None
    }

    /// C `append_honorific(buf)`: how a shopkeeper addresses the hero, by
    /// `honored[rn2(4) + u.uevent.udemigod]`.
    // C: shk.c append_honorific
    pub(crate) fn append_honorific(&mut self) -> (usize, Honorific) {
        let rank = self.rn2(4) as usize + usize::from(self.plight.uevent.udemigod);
        let female = self.flags_female();
        let youmonst = self.youmonst_data();
        let elf = match self.hero.polymorph.is_some() {
            true => youmonst.is_some_and(is_elf),
            false => self.hero_race == RaceId::Elf,
        };
        let address = if youmonst.is_some_and(is_vampire) {
            if female {
                Honorific::DarkLady
            } else {
                Honorific::DarkLord
            }
        } else if elf {
            if female {
                Honorific::Hiril
            } else {
                Honorific::Hir
            }
        } else if !youmonst.is_some_and(is_human) {
            Honorific::Creature
        } else if female {
            Honorific::Lady
        } else {
            Honorific::Sir
        };
        (rank, address)
    }

    /// The object is C's `OBJ_FREE`: in limbo and not on `billobjs`.
    pub(crate) fn obj_free(&self, obj: ItemId) -> bool {
        self.arena.items[obj].location == ItemLocation::Limbo && !self.level.billobjs.contains(&obj)
    }

    /// C `carried(obj)`: in the hero's pack.
    pub(crate) fn obj_carried(&self, obj: ItemId) -> bool {
        self.arena.items[obj].location == ItemLocation::CarriedBy(self.player_id)
    }
}

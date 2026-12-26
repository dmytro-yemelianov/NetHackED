//! What is in a new container (C `mkbox_cnts`) and putting an object in one.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::items::BOXIPROBS;
use nethacked_data::ItemKindId as K;
use nethacked_types::{Buc, ItemClass};

use super::select::class_of;
use super::Birthplace;
use crate::events::GameEvent;
use crate::object_timers::ObjectTimerTarget;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mkbox_cnts(box)`: up to 20 corpses in an ice box, up to 7 objects
    /// in a chest, up to 1 in a bag. The hero's first sack is empty.
    // C: mkobj.c mkbox_cnts
    pub(super) fn mkbox_cnts(&mut self, id: ItemId, place: Birthplace) {
        let otyp = self.otyp(id);
        let locked = self.arena.items[id].locked;
        let n = match otyp {
            Some(K::ICE_BOX) => 20,
            Some(K::CHEST) if locked => 7,
            Some(K::CHEST) => 5,
            Some(K::LARGE_BOX) if locked => 5,
            Some(K::LARGE_BOX) => 3,
            Some(K::SACK | K::OILSKIN_SACK) if self.scheduler.turn <= 1 && !place.in_mklev => 0,
            Some(K::SACK | K::OILSKIN_SACK | K::BAG_OF_HOLDING) => 1,
            _ => 0,
        };
        for _ in 0..self.rn2(n + 1) {
            let made = if otyp == Some(K::ICE_BOX) {
                Some(self.mk_ice_box_corpse(place))
            } else {
                self.mk_box_object(otyp == Some(K::BAG_OF_HOLDING), place)
            };
            if let Some(made) = made {
                self.add_to_container(id, made);
            }
        }
    }

    /// A corpse frozen from the start: no age and no timer.
    // C: mkobj.c mkbox_cnts
    fn mk_ice_box_corpse(&mut self, place: Birthplace) -> ItemId {
        let id = self.mksobj_in(K::CORPSE, true, false, place);
        self.arena.items[id].obj.age = 0;
        self.cancel_object_timers(ObjectTimerTarget::Active(id));
        id
    }

    /// An object of `boxiprobs`: gold for the level, a gem for a rock, and no
    /// other bag or wand of cancellation in a bag of holding. `None` if a
    /// pack turned its class off.
    // C: mkobj.c mkbox_cnts
    fn mk_box_object(&mut self, in_bag: bool, place: Birthplace) -> Option<ItemId> {
        let class = class_of(BOXIPROBS, self.rnd(100));
        let id = self.mkobj_in(Some(class), false, place)?;
        if class == ItemClass::Coin {
            // 2.5 x the level's usual amount
            let usual = self.level_difficulty(place.branch, place.depth);
            let quan = self.rnd(usual as u32 + 2) * self.rnd(75);
            self.arena.items[id].quantity = quan;
            self.set_own_weight(id);
        } else {
            while self.otyp(id) == Some(K::ROCK) {
                let gem = self.rnd_class(K::DILITHIUM_CRYSTAL, K::LOADSTONE);
                self.set_otyp(id, gem);
                if self.arena.items[id].quantity > 2 {
                    self.arena.items[id].quantity = 1;
                }
                self.set_own_weight(id);
            }
        }
        if in_bag && matches!(self.otyp(id), Some(K::BAG_OF_HOLDING | K::BAG_OF_TRICKS)) {
            self.set_otyp(id, K::SACK);
            self.arena.items[id].enchantment = 0;
            self.set_own_weight(id);
        } else if in_bag {
            while self.otyp(id) == Some(K::WAN_CANCELLATION) {
                let wand = self.rnd_class(K::WAN_LIGHT, K::WAN_LIGHTNING);
                self.set_otyp(id, wand);
            }
        }
        Some(id)
    }

    /// C `obj->otyp = otyp`: the record takes the type's identity and keeps
    /// the rest. The caller weighs it again where C does.
    pub(crate) fn set_otyp(&mut self, id: ItemId, otyp: K) {
        let (loc, buc) = (ItemLocation::Limbo, Buc::Uncursed);
        let Some(new) = self.ruleset.create_item_record_by_id(otyp, loc, buc) else {
            return;
        };
        let item = &mut self.arena.items[id];
        item.definition = new.definition;
        item.name = new.name;
        item.class = new.class;
        item.is_container = new.is_container;
        item.is_bag_of_holding = new.is_bag_of_holding;
        item.is_ice_box = new.is_ice_box;
    }

    /// C `add_to_container(container, obj)` of an object that someone held: a
    /// crysknife that goes into a container nobody carries reverts.
    // C: mkobj.c add_to_container
    pub(crate) fn put_in_container(
        &mut self,
        container: ItemId,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> ItemId {
        if !matches!(
            self.arena.items[container].location,
            ItemLocation::CarriedBy(_)
        ) {
            self.obj_no_longer_held(obj, events);
        }
        self.merge_into_container(container, obj, events)
    }

    /// C `add_to_container(container, obj)`: into the container, or into a
    /// stack there; returns the object that holds it. What leaves a hand goes
    /// by [`Self::put_in_container`], which tells of the globs that merge:
    /// here a level or a statue is made, or the object may not merge.
    // C: mkobj.c add_to_container
    pub fn add_to_container(&mut self, container: ItemId, obj: ItemId) -> ItemId {
        self.merge_into_container(container, obj, &mut Vec::new())
    }

    /// `add_to_container` past what a hand lets go of.
    // C: mkobj.c add_to_container
    fn merge_into_container(
        &mut self,
        container: ItemId,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> ItemId {
        for otmp in self.arena.items_in_container(container) {
            if self.merged(otmp, obj, events) {
                return otmp;
            }
        }
        self.arena
            .set_location(obj, ItemLocation::InContainer(container));
        obj
    }

    /// C `container_weight(object)`: the object's weight again. The
    /// containers around it need no write: the record keeps the container's
    /// own weight, and `weight` adds what is in it.
    // C: mkobj.c container_weight
    pub fn container_weight(&mut self, object: ItemId) {
        self.set_own_weight(object);
    }

    /// C `obj_extract_self(obj)`: `obj` is on no list: no floor, no pack, not
    /// that of one on its way either, and no box has it.
    // C: mkobj.c obj_extract_self
    pub(crate) fn obj_extract_self(&mut self, obj: ItemId) {
        if self.arena.items[obj].location == ItemLocation::Migrating {
            self.carry.migrating_objs.retain(|m| m.item != obj);
            for m in &mut self.migrating {
                m.pack.retain(|o| *o != obj);
            }
        }
        self.arena.set_location(obj, ItemLocation::Limbo);
    }

    /// C `dealloc_obj(obj)` of an object no one saw: it is gone with its
    /// timers and its contents.
    // C: mkobj.c dealloc_obj
    pub(crate) fn dealloc_obj(&mut self, id: ItemId) {
        for child in self.arena.items_in_container(id) {
            self.dealloc_obj(child);
        }
        self.cancel_object_timers(ObjectTimerTarget::Active(id));
        self.tin_leaves(id);
        if self.attack.thrownobj == Some(id) {
            self.attack.thrownobj = None;
        }
        if self.arena.items.contains_key(id) && self.obj_sheds_light(id) {
            self.vision.full_recalc = true; // C `del_light_source`
        }
        self.arena.destroy_item(id);
    }
}

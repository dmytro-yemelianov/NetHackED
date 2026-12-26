//! Putting an object into a carried container (C pickup.c `in_container`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::mondata::bigmonst;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::{BallLine, Messages};
use nethacked_types::ItemClass;

use crate::end::{Killer, MAGICAL_EXPLOSION};
use crate::events::GameEvent;
use crate::identify::is_box;
use crate::world::{say, SimulationWorld};

/// What `in_container` did: C's 1, 0 and -1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stashed {
    /// The object is in the container.
    In,
    /// It stays in the pack.
    Kept,
    /// Stop: the container blew up, or the hero touched a cockatrice.
    Stop,
    /// The shopkeeper asks whether to sell it; [`SimulationWorld::stow`] goes on.
    Asked,
}

impl SimulationWorld {
    /// C `in_container(obj)` with `gc.current_container` the `container`, in
    /// the pack or underfoot.
    // C: pickup.c in_container
    pub(crate) fn in_container(
        &mut self,
        obj: ItemId,
        container: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Stashed {
        if !self.may_stash(obj, container, events) {
            return Stashed::Kept;
        }
        if Some(obj) == self.uwep() {
            if self.welded_learn(Some(obj)) {
                self.weldmsg(Some(obj), events);
                return Stashed::Kept;
            }
            self.setuwep(None, events);
        } else if Some(obj) == self.uswapwep() {
            self.set_uswapwep(None);
        } else if Some(obj) == self.uquiver() {
            self.set_uquiver(None);
        }
        if self.fatal_corpse_mistake(obj, false, events) {
            return Stashed::Stop;
        }
        // boxes, boulders, and big statues can't fit into any container
        let otyp = self.otyp(obj);
        let big_statue = otyp == Some(K::STATUE)
            && self
                .corpsenm(obj)
                .is_some_and(|m| bigmonst(&self.ruleset.monsters[m]));
        if otyp == Some(K::ICE_BOX)
            || otyp.is_some_and(is_box)
            || otyp == Some(K::BOULDER)
            || big_statue
        {
            let (what, into) = (self.xname_observe(obj), self.xname_observe(container));
            say(
                events,
                &Messages::cannot_fit_into(&what, &into, self.locale),
            );
            return Stashed::Kept;
        }
        self.freeinv(obj, events);
        if self.obj_is_burning(obj) {
            self.snuff_lit(obj, events);
        }
        let was_unpaid = self.arena.items[obj].obj.unpaid;
        // gold is deferred until after the put-in message
        if self.shops_container(container) && self.arena.items[obj].class != ItemClass::Coin {
            // sellobj() will take an unpaid item off the shop bill
            self.sellobj(obj, self.hero_coord(), events);
            if self.pending.is_some() {
                return Stashed::Asked;
            }
        }
        self.stow(obj, container, was_unpaid, events)
    }

    /// Whether `container` stands on the floor of a shop.
    pub(super) fn shops_container(&mut self, container: ItemId) -> bool {
        match self.arena.items[container].location {
            ItemLocation::Floor(at) => self.costly_spot(at),
            _ => false,
        }
    }

    /// `in_container` once `obj`, out of the pack, is sold or not; `was_unpaid`:
    /// it was on the bill.
    // C: pickup.c in_container
    pub(crate) fn stow(
        &mut self,
        obj: ItemId,
        container: ItemId,
        was_unpaid: bool,
        events: &mut Vec<GameEvent>,
    ) -> Stashed {
        let icebox = self.otyp(container) == Some(K::ICE_BOX);
        if !icebox && self.arena.items[container].is_bag_of_holding && self.bag_explodes(obj) {
            self.blow_up_bag(obj, container, was_unpaid, events);
            return Stashed::Stop;
        }
        // the ice box stops the corpse's timers: the engine's frozen corpse
        // is one in an ice box, for a moment before `add_to_container`
        let frozen = self.corpse_freeze_snapshot(obj);
        self.arena.items[obj].location = ItemLocation::InContainer(container);
        self.apply_corpse_freeze_transitions(frozen);
        self.arena.items[obj].location = ItemLocation::Limbo;
        let (name, into) = (self.doname_observe(obj), self.xname_observe(container));
        say(events, &Messages::you_put_into(&name, &into, self.locale));
        // gold in a container always needs to be added to credit
        let gold = self.arena.items[obj].class == ItemClass::Coin;
        match self.arena.items[container].location {
            ItemLocation::Floor(at) if gold => self.sellobj(obj, at, events),
            _ => {}
        }
        self.put_in_container(container, obj, events);
        // C's `owt = weight(container)`: the engine's `weight` adds the
        // contents each time it is asked
        Stashed::In
    }

    /// `in_container`'s refusals before the weapon slots.
    // C: pickup.c in_container
    fn may_stash(&mut self, obj: ItemId, container: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        let otyp = self.otyp(obj);
        let worn = WornMask(WornMask::W_ARMOR.0 | WornMask::W_ACCESSORY.0);
        let line = if self.is_bc(obj) {
            Messages::ball_line(BallLine::MustBeKidding, loc).to_string()
        } else if obj == container {
            Messages::topological_exercise(loc).to_string()
        } else if self.owornmask(obj).intersects(worn) {
            let icebox = self.otyp(container) == Some(K::ICE_BOX);
            let verb = if icebox { "refrigerate" } else { "stash" };
            Messages::canletgo(verb, None, loc)
        } else if otyp == Some(K::LOADSTONE) && self.arena.items[obj].buc.is_cursed() {
            self.set_bknown(obj, true);
            Messages::stone_wont_leave(self.arena.items[obj].quantity != 1, loc).into()
        } else if matches!(
            otyp,
            Some(K::AMULET_OF_YENDOR | K::CANDELABRUM_OF_INVOCATION)
                | Some(K::BELL_OF_OPENING | K::SPE_BOOK_OF_THE_DEAD)
        ) {
            Messages::cannot_be_confined(&self.xname_observe(obj), loc)
        } else if self.leash_in_use(obj) {
            Messages::attached_to_your_pet(&self.tobjnam_observe(obj, Some("are")), loc)
        } else {
            return true;
        };
        say(events, &line);
        false
    }

    /// C `mbag_explodes(obj, 0)` of the core's form, its rolls the taped
    /// `rn2`.
    // C: pickup.c mbag_explodes
    pub(super) fn bag_explodes(&mut self, obj: ItemId) -> bool {
        let tree = self.bag_check_tree(obj);
        nethacked_core::mbag_explodes(&tree, 0, &mut |bound| self.rn2(bound))
    }

    /// `in_container`'s bag of holding that blows up with `obj`, which was
    /// never put in.
    // C: pickup.c in_container
    fn blow_up_bag(
        &mut self,
        obj: ItemId,
        bag: ItemId,
        was_unpaid: bool,
        events: &mut Vec<GameEvent>,
    ) {
        // explicitly mention what item is triggering the explosion
        let name = self.doname_observe(obj);
        say(
            events,
            &Messages::blasted_by_magical_explosion(&name, self.locale),
        );
        // did not actually insert obj yet
        if was_unpaid {
            self.addtobill(obj, false, false, true, events);
        }
        if self.otyp(obj) == Some(K::BAG_OF_HOLDING) {
            self.do_boh_explosion(obj, events); // one bag of holding into another
        }
        self.obfree(obj);
        if self.shops_container(bag) {
            // addtobill() clears no charge; we need to set it back so that
            // useupf() doesn't double bill
            let no_charge = self.arena.items[bag].obj.no_charge;
            self.addtobill(bag, false, false, false, events);
            self.arena.items[bag].obj.no_charge = no_charge;
        }
        self.do_boh_explosion(bag, events);
        match self.arena.items[bag].location {
            ItemLocation::Floor(_) => {
                let quan = self.arena.items[bag].quantity;
                self.useupf(bag, quan, events);
            }
            _ => self.useup(bag),
        }
        let dmg = self.d(6, 6) as i32;
        self.losehp(dmg, Killer::an(MAGICAL_EXPLOSION), events);
    }
}

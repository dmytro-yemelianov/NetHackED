//! Putting an object into a carried container (C pickup.c `in_container`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::mondata::bigmonst;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::Messages;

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
}

impl SimulationWorld {
    /// C `in_container(obj)` with `gc.current_container` the carried
    /// `container`.
    // not modelled: the ball and chain (`uball`, `uchain`), a leash tied to
    // a pet (`leashmon`), a burning object's `snuff_lit` (M7)
    // not modelled: a floor container's shop sale (`sellobj_state`,
    // `sellobj`), its bill (`costly_spot`, `addtobill`) and its `obj_here`
    // and `useupf` when it blows up: the engine puts into carried containers
    // only (M8)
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
        if self.fatal_corpse_mistake(obj, events) {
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
        self.freeinv(obj);
        let icebox = self.otyp(container) == Some(K::ICE_BOX);
        if !icebox && self.arena.items[container].is_bag_of_holding && self.bag_explodes(obj) {
            self.blow_up_bag(obj, container, events);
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
        self.add_to_container(container, obj);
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
        let line = if obj == container {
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
        } else {
            return true;
        };
        say(events, &line);
        false
    }

    /// C `mbag_explodes(obj, 0)` of the core's form.
    fn bag_explodes(&mut self, obj: ItemId) -> bool {
        let tree = self.bag_check_tree(obj);
        let rng = &mut self.rng;
        nethacked_core::mbag_explodes(&tree, 0, &mut |bound| {
            rand::Rng::random_range(rng, 0..bound.max(1))
        })
    }

    /// `in_container`'s bag of holding that blows up with `obj`, which was
    /// never put in.
    // C: pickup.c in_container
    fn blow_up_bag(&mut self, obj: ItemId, bag: ItemId, events: &mut Vec<GameEvent>) {
        // explicitly mention what item is triggering the explosion
        let name = self.doname_observe(obj);
        say(
            events,
            &Messages::blasted_by_magical_explosion(&name, self.locale),
        );
        if self.otyp(obj) == Some(K::BAG_OF_HOLDING) {
            self.do_boh_explosion(obj); // one bag of holding into another
        }
        self.obfree(obj);
        self.do_boh_explosion(bag);
        self.useup(bag);
        let dmg = self.d(6, 6) as i32;
        self.losehp(dmg, Killer::an(MAGICAL_EXPLOSION), events);
    }
}

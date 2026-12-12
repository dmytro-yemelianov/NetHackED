//! The quiver (C `wield.c doquiver_core`): `Q`, `Q -` and `Q` with a
//! count. Readying takes no time, unless it empties the hands or ends
//! two-weapon combat.

use nethacked_arena::ItemId;
use nethacked_core::{ac::ArmorSlot, energy::NORMAL_SPEED};
use nethacked_i18n::Messages;
use nethacked_types::{ItemClass, SlotId};

use super::WORN_NOT_WEAPON;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// What getobj handed `doquiver_core`.
#[derive(Clone, Copy)]
pub(crate) enum Readied {
    /// `-` (C `hands_obj`).
    Hands,
    /// An object.
    Obj(ItemId),
    /// The part getobj split off a counted stack (C `objsplit.child_oid`),
    /// and the stack it came from.
    Split(ItemId, ItemId),
}

impl SimulationWorld {
    /// `Q`: ready the carried `idx`. Readying the wielded or alternate
    /// weapon is C's yes to "Ready all of them instead?" (A2 asks).
    // C: wield.c dowieldquiver
    pub fn quiver(&mut self, idx: SlotId) -> Vec<GameEvent> {
        self.ready_command("ready", Some(Readied::Obj(idx)))
    }

    /// `Q -`: empty the quiver.
    // C: wield.c dowieldquiver
    pub(crate) fn quiver_empty(&mut self) -> Vec<GameEvent> {
        self.ready_command("ready", Some(Readied::Hands))
    }

    /// `Q` with a count: getobj splits `count` off the stack `item`
    /// (invent.c:2075-2084) unless it is the whole stack.
    // C: wield.c dowieldquiver
    pub(crate) fn quiver_count(&mut self, item: SlotId, count: u32) -> Vec<GameEvent> {
        let pick = self.ready_pick(item, count);
        self.ready_command("ready", pick)
    }

    /// `f` with nothing quivered: `doquiver_core("fire")` readies
    /// `count` of the carried `item` (0: the whole stack), with C's
    /// "You ready:" line. The throw is a separate `Fire`.
    // C: dothrow.c dofire -> wield.c doquiver_core("fire")
    pub fn ready_to_fire(&mut self, item: SlotId, count: u32) -> Vec<GameEvent> {
        let pick = self.fire_pick(item, count);
        self.ready_command("fire", pick)
    }

    /// What getobj hands `doquiver_core("fire")` for `count` of `item`
    /// (0: the whole stack).
    pub(crate) fn fire_pick(&mut self, item: SlotId, count: u32) -> Option<Readied> {
        if count == 0 {
            Some(Readied::Obj(item))
        } else {
            self.ready_pick(item, count)
        }
    }

    /// What getobj hands `doquiver_core` for `count` of `item`: a split
    /// part unless the count covers the stack (`None`: a count of 0).
    fn ready_pick(&mut self, item: SlotId, count: u32) -> Option<Readied> {
        let quan = self.arena.items.get(item).map_or(0, |i| i.quantity);
        let carried = self.arena.items_carried_by(self.player_id).contains(&item);
        if count == 0 {
            None
        } else if count >= quan || !carried {
            Some(Readied::Obj(item))
        } else {
            Some(Readied::Split(self.splitobj(item, count), item))
        }
    }

    /// `doquiver_core(verb)` as a command, with its time.
    pub(crate) fn ready_command(&mut self, verb: &str, pick: Option<Readied>) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.doquiver_core(verb, pick, &mut events) {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// `doquiver_core(verb)` after getobj (`None`: cancelled). Returns
    /// whether time passes. Not modelled: `gm.multi = 0` (no repeat) and
    /// `reset_remarm` (the `A` command's list, A1).
    // C: wield.c doquiver_core
    pub(crate) fn doquiver_core(
        &mut self,
        verb: &str,
        pick: Option<Readied>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let was_twoweap = self.worn().twoweap();
        if self.arena.items_carried_by(self.player_id).is_empty() {
            say(events, Messages::nothing_to_ready(self.locale));
            return false;
        }
        let newquiver = match pick {
            None => return false,
            Some(Readied::Hands) => {
                let already = self.uquiver().is_none();
                say(
                    events,
                    Messages::no_ammunition_readied(already, self.locale),
                );
                self.set_uquiver(None);
                return false;
            }
            Some(Readied::Split(child, parent)) => {
                if self.uquiver() == Some(parent) {
                    self.unsplitobj(child, parent);
                    say(events, Messages::ammunition_already_readied(self.locale));
                    return false;
                } else if self.arena.items.get(child).map(|i| i.class) == Some(ItemClass::Coin) {
                    say(events, Messages::ready_part_of_gold(self.locale));
                    self.unsplitobj(child, parent);
                    return false;
                }
                (child, false)
            }
            Some(Readied::Obj(obj)) => match self.quiver_from(verb, obj, events) {
                Some(was_uwep) => (obj, was_uwep),
                None => return false,
            },
        };
        self.quivering(verb, newquiver, was_twoweap, events)
    }

    /// `doquiver_core`'s checks of a whole object: `None` refuses (no
    /// time; a welded weapon's refusal is C's `ECMD_TIME` only for a
    /// weapon whose curse was unknown, and the engine has no `bknown`),
    /// else whether it was the wielded weapon.
    fn quiver_from(
        &mut self,
        verb: &str,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Option<bool> {
        if !self.arena.items_carried_by(self.player_id).contains(&obj) {
            say(events, Messages::no_such_object(self.locale));
            return None;
        } else if Some(obj) == self.uquiver() {
            say(events, Messages::ammunition_already_readied(self.locale));
            return None;
        } else if self.owornmask(obj).bits() & WORN_NOT_WEAPON != 0 {
            say(events, &Messages::cannot_wield_that(verb, self.locale));
            return None;
        } else if Some(obj) == self.uwep() {
            if self.welded(self.uwep()) {
                self.weldmsg(self.uwep(), events);
                // not modelled: weld_res, !uwep->bknown -> ECMD_TIME (M4)
                return None;
            }
            // C's "Ready all of them instead?" was answered yes (A2)
            self.setuwep(None);
            self.untwoweapon(events);
            return Some(true);
        } else if Some(obj) == self.uswapwep() {
            self.set_uswapwep(None);
            self.untwoweapon(events);
        }
        Some(false)
    }

    /// `doquiver_core`'s `quivering:` label.
    fn quivering(
        &mut self,
        verb: &str,
        (newquiver, was_uwep): (ItemId, bool),
        was_twoweap: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let line = if verb == "ready" {
            // place item in quiver before printing so that inventory
            // feedback includes "(at the ready)"
            self.set_uquiver(Some(newquiver));
            self.prinv(None, newquiver, None)
        } else {
            // "fire": the prefix describes the action, so no "(at the ready)"
            let line = self.prinv(Some(Messages::you_ready(self.locale)), newquiver, None);
            self.set_uquiver(Some(newquiver));
            line
        };
        say(events, &line);
        if was_uwep {
            let gloves = self.worn_in(ArmorSlot::Gloves).is_some();
            say(
                events,
                &Messages::now_empty_handed(true, gloves, self.locale),
            );
            true
        } else if was_twoweap && !self.worn().twoweap() {
            say(events, Messages::no_longer_twoweap(false, self.locale));
            true
        } else {
            false
        }
    }
}

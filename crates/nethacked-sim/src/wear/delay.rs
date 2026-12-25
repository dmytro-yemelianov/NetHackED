//! The armor's delay as C runs it: `nomul(-oc_delay)` with "dressing up" or
//! "disrobing", then `unmul` calls `afternmv` (the slot's `_on` or `_off`,
//! kept as [`Worn::dressing`](crate::worn::Worn)); `cancel_don` and
//! `stop_donning` cut it short. C: do_wear.c accessory_or_armor_on,
//! armoroff, cancel_don, stop_donning; hack.c unmul; steal.c
//! remove_worn_item.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot::{Boots, Cloak, Gloves, Helmet, Shield, Shirt, Suit};
use nethacked_core::ActionAst;
use nethacked_data::WornMask;
use nethacked_i18n::Messages;

use crate::actions::equipment::Dressing;
use crate::attack_state::PlnMsg;
use crate::events::GameEvent;
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `afternmv = <slot>_on` (or `_off`) and, for a delay, `nomul(-delay)`
    /// with its `multi_reason` and `nomovemsg`.
    pub(crate) fn start_dressing(&mut self, item: ItemId, putting_on: bool, delay: u32) {
        self.worn.dressing = Some(Dressing {
            item,
            putting_on,
            turns_left: delay,
        });
        if delay == 0 {
            return;
        }
        let (msg, why) = if putting_on {
            (NoMoveMsg::FinishDressing, MultiReason::DressingUp)
        } else {
            (NoMoveMsg::FinishTakingOff, MultiReason::Disrobing)
        };
        self.nomul_helpless(delay, msg, why);
        self.moveloop.usleep = 0;
    }

    /// C reads no command while the armor's delay runs (`nomul(-delay)`,
    /// "dressing up" or "disrobing"): a command given meanwhile waits until
    /// the delay's turns have passed. A wait is one of those turns.
    // C: allmain.c moveloop_core
    pub(crate) fn finish_armor_delay(&mut self, action: &ActionAst) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if matches!(action, ActionAst::Wait) {
            return events;
        }
        let dressing = |w: &Self| {
            let why = &w.moveloop.multi_reason;
            w.worn.dressing.is_some()
                && w.hero_helpless()
                && matches!(why, Some(MultiReason::DressingUp | MultiReason::Disrobing))
        };
        while dressing(self) && self.hero_in_play() {
            events.extend(self.act(ActionAst::Wait));
        }
        events
    }

    /// C `cancel_don`'s `gm.multi = 0` and `gn.nomovemsg = 0`, which
    /// [`Worn::cancel_don`](crate::worn::Worn) leaves to the world.
    pub(crate) fn apply_cancel_don(&mut self) {
        if std::mem::take(&mut self.worn.takeoff.unmul) {
            self.hero.afflictions.transient.helpless = 0;
            self.moveloop.multi = 0;
            self.moveloop.nomovemsg = None;
        }
    }

    /// C `unmul(msg)`: the helplessness ends now with `msg` (empty: no
    /// line), then `afternmv` runs.
    // C: hack.c unmul
    pub(crate) fn unmul(&mut self, msg: &str, events: &mut Vec<GameEvent>) {
        self.hero.afflictions.transient.helpless = 0;
        self.moveloop.multi = 0;
        self.moveloop.nomovemsg = None;
        if !msg.is_empty() {
            say(events, msg);
        }
        self.after_unmul(events);
    }

    /// The `nomovemsg` of armor taken off with a delay, "You finish taking
    /// off your <simple name>." (C `armoroff`'s `offdelaybuf`).
    pub(crate) fn finish_taking_off_line(&self) -> Option<String> {
        if self.moveloop.nomovemsg != Some(NoMoveMsg::FinishTakingOff) {
            return None;
        }
        let item = self.worn.dressing.as_ref()?.item;
        let what = self.armor_simple_name(item);
        Some(Messages::finish_taking_off(what, self.locale))
    }

    /// C `unmul`'s call of `afternmv` for armor: the slot's `_on` or `_off`
    /// (the armor's slot decides which, as C set it).
    pub(crate) fn run_afternmv(&mut self, d: Dressing, events: &mut Vec<GameEvent>) {
        events.push(GameEvent::DressingFinished {
            item: d.item,
            putting_on: d.putting_on,
        });
        let Some(slot) = self.armcat(d.item) else {
            return;
        };
        if d.putting_on {
            self.slot_on(slot, events);
        } else {
            self.slot_off(slot, events);
        }
        // not here: C find_ac waits for the next player input (allmain.c)
    }

    /// Kept for the turn loop's call after [`Self::advance_multi`], which now
    /// runs the armor's delay as C's `afternmv`.
    #[allow(clippy::ptr_arg)] // the caller in turns.rs passes its lines
    pub(crate) fn tick_dressing(&mut self, _events: &mut Vec<GameEvent>) {}

    /// C `stop_donning(stolenobj)`: armor being put on or taken off stops,
    /// "You stop putting on <it>." (silent for the stolen armor coming
    /// off), and armor being put on comes off.
    // C: do_wear.c stop_donning
    pub(crate) fn stop_donning(&mut self, stolenobj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let carried = self.invent();
        let Some(otmp) = carried.into_iter().find(|o| {
            self.worn.owornmask(*o).intersects(WornMask::W_ARMOR) && self.worn.donning(*o)
        }) else {
            return;
        };
        let putting_on = !self.worn.doffing(otmp);
        self.worn.cancel_don();
        self.apply_cancel_don();
        events.push(GameEvent::DressingInterrupted {
            item: otmp,
            putting_on,
        });
        let buf = if putting_on || Some(otmp) != stolenobj {
            Messages::stop_donning(putting_on, &self.thesimpleoname(otmp), self.locale)
        } else {
            // C result = -gm.multi, 0 once cancel_don cleared it
            String::new()
        };
        self.unmul(&buf, events);
        if putting_on {
            self.remove_worn_item(otmp, false, events);
        }
    }

    /// C `worn_item_removal(mon, obj)`: "<Mon> removes your <obj>." ("disarms"
    /// for a weapon slot, "takes off" for armor), then `remove_worn_item`,
    /// whose `_off` may say more (a landing, a freed throat). The line is
    /// `iflags.last_msg` (`PLNMSG_MON_TAKES_OFF_ITEM`) until another follows.
    // C: steal.c worn_item_removal
    pub(crate) fn worn_item_removal(
        &mut self,
        mon: nethacked_arena::ActorId,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        // doname (steal.c:302)
        self.observe_for_name(obj);
        let objbuf =
            Messages::stolen_worn_name(&self.doname_drawn(obj), self.worn.uchain == Some(obj), loc);
        let mask = self.worn.owornmask(obj);
        let weapon = mask.intersects(WornMask::W_WEAPONS);
        let accessory = mask.intersects(WornMask::W_ACCESSORY);
        let monnam = nethacked_i18n::monnam::some_monnam_cap(&self.augmented_view(mon), loc);
        let line = Messages::mon_removes_worn(&monnam, weapon, accessory, &objbuf, loc);
        self.say_flagged(events, &line, PlnMsg::MonTakesOffItem);
        // removal might trigger more messages (due to loss of Lev|Fly)
        self.remove_worn_item(obj, true, events);
    }

    /// C `remove_worn_item(obj, unchain_ball)`: the item leaves its slot
    /// through its `_off` (which may tell of it), a weapon its hand. The ball
    /// and the chain go with `unchain_ball` alone.
    // C: steal.c remove_worn_item
    pub(crate) fn remove_worn_item(
        &mut self,
        obj: ItemId,
        unchain_ball: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.worn.donning(obj) {
            self.worn.cancel_don();
            self.apply_cancel_don();
        }
        if self.worn.owornmask(obj).bits() == 0 {
            return;
        }
        // keeps emergency_disrobe and lava from it while it comes off
        let oldinuse = std::mem::replace(&mut self.arena.items[obj].obj.in_use, true);
        self.off_its_slot(obj, unchain_ball, events);
        if let Some(item) = self.arena.items.get_mut(obj) {
            item.obj.in_use = oldinuse;
        }
    }

    // C: part of steal.c remove_worn_item
    fn off_its_slot(&mut self, obj: ItemId, unchain_ball: bool, events: &mut Vec<GameEvent>) {
        let mask = self.worn.owornmask(obj);
        if mask.intersects(WornMask::W_ARMOR) {
            if self.worn.uskin == Some(obj) {
                // C impossible(): removing embedded scales?
                self.skinback(true, events); // uarm = uskin; uskin = 0;
            }
            // C's `obj == uarm`, `uarmc`, `uarmf`, `uarmg`, `uarmh`, `uarms`, `uarmu`
            let held = [Suit, Cloak, Boots, Gloves, Helmet, Shield, Shirt]
                .into_iter()
                .find(|s| self.worn.worn_in(*s) == Some(obj));
            match held {
                Some(slot) => self.slot_off(slot, events),
                // catchall -- should never happen
                None => self.setworn_said(None, WornMask(mask.0 & WornMask::W_ARMOR.0), events),
            }
        } else if mask.intersects(WornMask::W_AMUL) {
            self.amulet_off(events);
        } else if mask.intersects(WornMask::W_RING) {
            self.ring_gone(obj, events);
        } else if mask.intersects(WornMask::W_TOOL) {
            self.blindf_off(Some(obj), events);
        } else if mask.intersects(WornMask::W_WEAPONS) {
            if self.uwep() == Some(obj) {
                self.uwepgone(events);
            }
            if self.uswapwep() == Some(obj) {
                self.uswapwepgone();
            }
            if self.uquiver() == Some(obj) {
                self.uqwepgone();
            }
        }
        let bound = WornMask(WornMask::W_BALL.0 | WornMask::W_CHAIN.0);
        let mask = self.worn.owornmask(obj);
        if mask.intersects(bound) {
            if unchain_ball {
                self.unpunish(events);
            }
        } else if mask.bits() != 0 {
            self.setnotworn_said(obj, events);
        }
    }
}

//! Taking off: C do_wear.c `dotakeoff`, `armor_or_accessory_off`,
//! `select_off`, `armoroff`, `cursed` and `off_msg`.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::Messages;

use super::Ecmd;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `dotakeoff` once `getobj` picked `obj`.
    // C: do_wear.c dotakeoff
    pub(crate) fn dotakeoff(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> Ecmd {
        let w = &self.worn;
        let accessories = [w.uleft, w.uright, w.uamul, w.ublindf];
        if w.armor().next().is_none() && accessories.iter().all(Option::is_none) {
            // not modelled: uskin, "The dragon scales are merged with your skin!" (M7)
            say(events, Messages::not_wearing_armor(self.locale));
            return Ecmd::Ok;
        }
        self.armor_or_accessory_off(obj, events)
    }

    /// C `armor_or_accessory_off(obj)`: what must come off first, then
    /// `select_off` and the item's `armoroff` or `_off`.
    // C: do_wear.c armor_or_accessory_off
    pub(crate) fn armor_or_accessory_off(
        &mut self,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Ecmd {
        let w = &self.worn;
        if !w
            .owornmask(obj)
            .intersects(WornMask::W_ARMOR | WornMask::W_ACCESSORY)
        {
            say(events, Messages::not_wearing_that(self.locale));
            return Ecmd::Ok;
        }
        let is = |slot: Option<ItemId>| slot == Some(obj);
        // not modelled: uskin, "; it's embedded" (M7)
        if (is(w.uarm) && w.uarmc.is_some())
            || (is(w.uarmu) && (w.uarmc.is_some() || w.uarm.is_some()))
        {
            let mut what = String::new();
            if let Some(c) = w.uarmc {
                what.push_str(self.cloak_simple_name(Some(c)));
            }
            if let (true, Some(suit)) = (is(w.uarmu), w.uarm) {
                if w.uarmc.is_some() {
                    what.push_str(" and ");
                }
                what.push_str(self.suit_simple_name(suit));
            }
            say(events, &Messages::cant_take_that_off(&what, self.locale));
            return Ecmd::Ok;
        }
        self.worn.reset_remarm();
        self.select_off(obj, events);
        if self.worn.takeoff.mask == 0 {
            return Ecmd::Ok;
        }
        self.worn.reset_remarm();
        let w = &self.worn;
        if w.owornmask(obj).intersects(WornMask::W_ARMOR) {
            self.armoroff(obj, events);
        } else if is(w.uright) || is(w.uleft) {
            self.off_msg(obj, events);
            self.ring_off(obj, events);
        } else if is(w.uamul) {
            self.amulet_off(events);
        } else if is(w.ublindf) {
            self.blindf_off(Some(obj), events);
        }
        Ecmd::Time
    }

    /// C `select_off(otmp)`: unless something keeps `otmp` on (C's text),
    /// it joins `takeoff.mask`.
    // C: do_wear.c select_off
    pub(crate) fn select_off(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let refusal = self
            .ring_off_refusal(otmp)
            .or_else(|| self.gloves_off_refusal(otmp))
            .or_else(|| self.body_off_refusal(otmp));
        if let Some(text) = refusal {
            say(events, &text);
            return;
        }
        // not modelled: a bear trap or the floor holding the boots (M6)
        let w = &self.worn;
        let spare = Some(otmp) == w.uquiver || (Some(otmp) == w.uswapwep && !w.twoweap);
        if !spare && self.cursed(otmp, events) {
            return;
        }
        // C's if-chain names the slot otmp fills, in this order
        const ORDER: [WornMask; 14] = [
            WornMask::W_ARM,
            WornMask::W_ARMC,
            WornMask::W_ARMF,
            WornMask::W_ARMG,
            WornMask::W_ARMH,
            WornMask::W_ARMS,
            WornMask::W_ARMU,
            WornMask::W_RINGL,
            WornMask::W_RINGR,
            WornMask::W_AMUL,
            WornMask::W_TOOL,
            WornMask::W_WEP,
            WornMask::W_SWAPWEP,
            WornMask::W_QUIVER,
        ];
        if let Some(m) = ORDER.into_iter().find(|m| self.worn.slot(*m) == Some(otmp)) {
            self.worn.takeoff.mask |= m.bits();
        }
    }

    /// `select_off` for a ring: a welded weapon in its hand, or cursed or
    /// slippery gloves over it.
    fn ring_off_refusal(&self, otmp: ItemId) -> Option<String> {
        let w = &self.worn;
        if Some(otmp) != w.uright && Some(otmp) != w.uleft {
            return None;
        }
        // not modelled: nolimbs forms, "The ring is stuck." (M7)
        let glib = self.uprop(Prop::Glib).intrinsic != 0;
        // not modelled: u.uhandedness; RING_ON_PRIMARY is uright, the hero is right-handed
        let primary = Some(otmp) == w.uright;
        let why = if self.welded(w.uwep) && (primary || self.bimanual(w.uwep)) {
            "free a weapon hand".to_string()
        } else if let Some(g) = w.uarmg.filter(|g| self.is_cursed(*g) || glib) {
            let slippery = if glib { "slippery " } else { "" };
            format!(
                "take off your {slippery}{}",
                self.gloves_simple_name(Some(g))
            )
        } else {
            return None;
        };
        // not modelled: set_bknown (M4)
        Some(Messages::cannot_to_remove_ring(&why, self.locale))
    }

    /// `select_off` for the gloves: a welded weapon, slippery fingers, a
    /// cockatrice corpse carried.
    fn gloves_off_refusal(&self, otmp: ItemId) -> Option<String> {
        let w = &self.worn;
        if Some(otmp) != w.uarmg {
            return None;
        }
        if self.welded(w.uwep) {
            let what = self.sword_or_weapon();
            return Some(Messages::gloves_while_wielding(what, self.locale));
        }
        if self.uprop(Prop::Glib).intrinsic != 0 {
            // not modelled: unpaid gloves, "The" (M4)
            let gloves = self.gloves_simple_name(Some(otmp));
            return Some(Messages::gloves_too_slippery(gloves, self.locale));
        }
        // not modelled: better_not_take_that_off's question with a cockatrice corpse carried; the agent asks (A1)
        None
    }

    /// `select_off` for the suit or the shirt: a cursed cloak or suit over
    /// it, or a welded two-hander.
    fn body_off_refusal(&self, otmp: ItemId) -> Option<String> {
        let w = &self.worn;
        if Some(otmp) != w.uarm && Some(otmp) != w.uarmu {
            return None;
        }
        let why = if let Some(c) = w.uarmc.filter(|c| self.is_cursed(*c)) {
            format!("remove your {}", self.cloak_simple_name(Some(c)))
        } else if Some(otmp) == w.uarmu && w.uarm.is_some_and(|a| self.is_cursed(a)) {
            "remove your suit".to_string()
        } else if self.welded(w.uwep) && self.bimanual(w.uwep) {
            format!("release your {}", self.sword_axe_or_weapon())
        } else {
            return None;
        };
        // not modelled: set_bknown (M4)
        Some(Messages::cannot_to_take_off(
            &why,
            &self.the_xname(otmp),
            self.locale,
        ))
    }

    /// C `cursed(otmp)`: a cursed item (a welded weapon) cannot come off,
    /// "You can't.  It is cursed."
    // C: do_wear.c cursed
    pub(crate) fn cursed(&self, otmp: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let stuck = if Some(otmp) == self.worn.uwep {
            self.welded(Some(otmp))
        } else {
            self.is_cursed(otmp)
        };
        if !stuck {
            return false;
        }
        let quan = self.arena.items.get(otmp).map_or(1, |i| i.quantity);
        let slot = self.armcat(otmp);
        let plural = matches!(slot, Some(ArmorSlot::Boots | ArmorSlot::Gloves))
            || self.otyp(otmp) == Some(K::LENSES)
            || quan > 1;
        // not modelled: bknown, "Despite your slippery fingers, you can't." (M4); set_bknown (M4)
        say(events, Messages::cant_it_is_cursed(plural, self.locale));
        true
    }

    /// C `armoroff(otmp)`: with a delay, `nomul(-delay)` "disrobing" and
    /// `afternmv`; at once, the slot's `_off` and `off_msg`.
    // C: do_wear.c armoroff
    pub(crate) fn armoroff(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        if self.cursed(otmp, events) {
            return;
        }
        let Some(slot) = self.armcat(otmp) else {
            return;
        };
        let delay = self.oc_delay(otmp);
        events.push(GameEvent::DressingStarted {
            item: otmp,
            putting_on: false,
        });
        if delay > 0 {
            self.start_dressing(otmp, false, delay);
        } else {
            events.push(GameEvent::DressingFinished {
                item: otmp,
                putting_on: false,
            });
            self.slot_off(slot, events);
            self.off_msg(otmp, events);
        }
        self.worn.takeoff.mask = 0;
        self.worn.takeoff.what = 0;
    }

    /// C `off_msg(otmp)`: "You were wearing <doname>."
    // C: do_wear.c off_msg
    pub(crate) fn off_msg(&self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        // C flags.verbose holds
        say(
            events,
            &Messages::were_wearing(&self.doname(otmp), self.locale),
        );
    }
}

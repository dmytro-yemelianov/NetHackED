//! Taking off: C do_wear.c `dotakeoff`, `armor_or_accessory_off`,
//! `select_off`, `armoroff`, `cursed` and `off_msg`.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::Messages;

use super::Ecmd;
use crate::events::GameEvent;
use crate::sight::UTrapType;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// C `W_WEP | W_RING`.
const WEP_OR_RING: WornMask =
    WornMask(WornMask::W_WEP.0 | WornMask::W_RINGL.0 | WornMask::W_RINGR.0);

impl SimulationWorld {
    /// C `dotakeoff` once `getobj` picked `obj`.
    // C: do_wear.c dotakeoff
    pub(crate) fn dotakeoff(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> Ecmd {
        let w = &self.worn;
        let accessories = [w.uleft, w.uright, w.uamul, w.ublindf];
        if w.armor().next().is_none() && accessories.iter().all(Option::is_none) {
            let line = match w.uskin {
                Some(_) => Messages::scales_merged(self.locale),
                None => Messages::not_wearing_armor(self.locale),
            };
            say(events, line);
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
        if is(w.uskin) {
            say(events, Messages::scales_embedded(self.locale));
            return Ecmd::Ok;
        }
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
            .or_else(|| self.boots_off_refusal(otmp))
            .or_else(|| self.body_off_refusal(otmp));
        if let Some(text) = refusal {
            say(events, &text);
            return;
        }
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

    /// `select_off` for the boots: a bear trap or the floor holds them.
    // C: do_wear.c select_off
    fn boots_off_refusal(&mut self, otmp: ItemId) -> Option<String> {
        if self.worn.uarmf != Some(otmp) || self.plight.utrap == 0 {
            return None;
        }
        let foot = self.body_part(self.player_id, Part::Foot);
        match self.plight.utraptype {
            UTrapType::BearTrap => Some(Messages::bear_trap_keeps_boots(foot, self.locale)),
            UTrapType::InFloor => {
                let what = self.surface(self.hero_coord());
                let feet = makeplural(foot);
                Some(Messages::stuck_cannot_pull_out(what, &feet, self.locale))
            }
            _ => None,
        }
    }

    /// `select_off` for a ring: a welded weapon in its hand, or cursed or
    /// slippery gloves over it.
    fn ring_off_refusal(&mut self, otmp: ItemId) -> Option<String> {
        let (uwep, uarmg) = (self.worn.uwep, self.worn.uarmg);
        if Some(otmp) != self.worn.uright && Some(otmp) != self.worn.uleft {
            return None;
        }
        // not modelled: nolimbs forms, "The ring is stuck." (M7)
        let glib = self.uprop(Prop::Glib).intrinsic != 0;
        // not modelled: u.uhandedness; RING_ON_PRIMARY is uright, the hero is right-handed
        let primary = Some(otmp) == self.worn.uright;
        let why = if self.welded_learn(uwep) && (primary || self.bimanual(uwep)) {
            "free a weapon hand".to_string() // welded() set its bknown
        } else if let Some(g) = uarmg.filter(|g| self.is_cursed(*g) || glib) {
            if !glib {
                self.set_bknown(g, true);
            }
            let slippery = if glib { "slippery " } else { "" };
            format!(
                "take off your {slippery}{}",
                self.gloves_simple_name(Some(g))
            )
        } else {
            return None;
        };
        Some(Messages::cannot_to_remove_ring(&why, self.locale))
    }

    /// `select_off` for the gloves: a welded weapon, slippery fingers, a
    /// cockatrice corpse carried.
    fn gloves_off_refusal(&mut self, otmp: ItemId) -> Option<String> {
        if Some(otmp) != self.worn.uarmg {
            return None;
        }
        if self.welded_learn(self.worn.uwep) {
            let what = self.sword_or_weapon();
            return Some(Messages::gloves_while_wielding(what, self.locale));
        }
        if self.uprop(Prop::Glib).intrinsic != 0 {
            let gloves = self.gloves_simple_name(Some(otmp));
            return Some(Messages::gloves_too_slippery(
                gloves,
                self.is_unpaid(otmp),
                self.locale,
            ));
        }
        // not modelled: better_not_take_that_off's question with a cockatrice corpse carried; the agent asks (A1)
        None
    }

    /// `select_off` for the suit or the shirt: a cursed cloak or suit over
    /// it, or a welded two-hander.
    fn body_off_refusal(&mut self, otmp: ItemId) -> Option<String> {
        let w = &self.worn;
        let (uarm, uwep) = (w.uarm, w.uwep);
        let shirt = Some(otmp) == w.uarmu;
        if Some(otmp) != uarm && !shirt {
            return None;
        }
        let why = if let Some(c) = w.uarmc.filter(|c| self.is_cursed(*c)) {
            self.set_bknown(c, true);
            format!("remove your {}", self.cloak_simple_name(Some(c)))
        } else if let Some(a) = uarm.filter(|a| shirt && self.is_cursed(*a)) {
            self.set_bknown(a, true);
            "remove your suit".to_string()
        } else if self.welded_learn(uwep) && self.bimanual(uwep) {
            format!("release your {}", self.sword_axe_or_weapon())
        } else {
            return None;
        };
        // the(xname(otmp)) (do_wear.c:2774)
        self.observe_for_name(otmp);
        Some(Messages::cannot_to_take_off(
            &why,
            &self.the_xname(otmp),
            self.locale,
        ))
    }

    /// C `cursed(otmp)`: a cursed item (a welded weapon) cannot come off,
    /// "You can't.  It is cursed."
    // C: do_wear.c cursed
    pub(crate) fn cursed(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let stuck = if Some(otmp) == self.worn.uwep {
            self.welded_learn(Some(otmp))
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
        // might be trying again after applying grease to hands
        let hands = match self.worn.uarmg {
            Some(_) => Some(otmp) == self.worn.uwep,
            None => self.worn.owornmask(otmp).intersects(WEP_OR_RING),
        };
        if self.uprop(Prop::Glib).intrinsic != 0 && self.bknown(otmp) && hands {
            let gloves = self.worn.uarmg.map(|g| self.gloves_simple_name(Some(g)));
            say(
                events,
                &Messages::cant_despite_slippery(gloves, self.locale),
            );
        } else {
            say(events, Messages::cant_it_is_cursed(plural, self.locale));
        }
        self.set_bknown(otmp, true);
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
    pub(crate) fn off_msg(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        // C flags.verbose holds
        self.observe_for_name(otmp);
        say(
            events,
            &Messages::were_wearing(&self.doname_drawn(otmp), self.locale),
        );
    }
}

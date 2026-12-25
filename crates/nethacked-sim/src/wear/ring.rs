//! Rings: C do_wear.c `Ring_on`, `Ring_off_or_gone` (`Ring_off`,
//! `Ring_gone`) and `adjust_attrib`. The ring's property itself comes and
//! goes with `setworn` (its `oc_oprop`); these add what C adds on top.

use nethacked_arena::ItemId;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId, Prop, WornMask};
use nethacked_i18n::Messages;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `Ring_on(obj)`, once `setworn` put it on a hand: it leaves the
    /// weapon slots, then the ring's own effect.
    // C: do_wear.c Ring_on
    pub(crate) fn ring_on(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let mut oldprop = self.oc_oprop(obj).map_or(0, |p| self.uprop(p).extrinsic);
        // can't use remove_worn_item(): it is already worn on a hand
        if self.worn.uwep == Some(obj) {
            self.setworn_said(None, WornMask::W_WEP, events);
        } else if self.worn.uswapwep == Some(obj) {
            self.set_uswapwep(None);
        } else if self.worn.uquiver == Some(obj) {
            self.set_uquiver(None);
        }
        let ring = WornMask::W_RING.bits();
        if oldprop & ring != ring {
            oldprop &= !ring;
        }
        let Some(otyp) = self.otyp(obj) else { return };
        self.ring_on_effect(obj, otyp, oldprop, events);
    }

    /// `Ring_on`'s switch: every C case by name.
    fn ring_on_effect(
        &mut self,
        obj: ItemId,
        otyp: ItemKindId,
        oldprop: u32,
        events: &mut Vec<GameEvent>,
    ) {
        match otyp {
            ItemKindId::RIN_TELEPORTATION
            | ItemKindId::RIN_REGENERATION
            | ItemKindId::RIN_SEARCHING
            | ItemKindId::RIN_HUNGER
            | ItemKindId::RIN_AGGRAVATE_MONSTER
            | ItemKindId::RIN_POISON_RESISTANCE
            | ItemKindId::RIN_FIRE_RESISTANCE
            | ItemKindId::RIN_COLD_RESISTANCE
            | ItemKindId::RIN_SHOCK_RESISTANCE
            | ItemKindId::RIN_CONFLICT
            | ItemKindId::RIN_TELEPORT_CONTROL
            | ItemKindId::RIN_POLYMORPH
            | ItemKindId::RIN_POLYMORPH_CONTROL
            | ItemKindId::RIN_FREE_ACTION
            | ItemKindId::RIN_SLOW_DIGESTION
            | ItemKindId::RIN_SUSTAIN_ABILITY
            | ItemKindId::MEAT_RING => {}
            ItemKindId::RIN_STEALTH => self.toggle_stealth(obj, oldprop, true, events),
            ItemKindId::RIN_WARNING => self.see_monsters(events),
            ItemKindId::RIN_SEE_INVISIBLE => self.ring_see_invisible_on(obj, oldprop, events),
            ItemKindId::RIN_INVISIBILITY => self.ring_invisibility_on(obj, oldprop, events),
            ItemKindId::RIN_LEVITATION => self.ring_of_levitation_on(obj, oldprop, events),
            ItemKindId::RIN_GAIN_STRENGTH
            | ItemKindId::RIN_GAIN_CONSTITUTION
            | ItemKindId::RIN_ADORNMENT
            | ItemKindId::RIN_INCREASE_ACCURACY
            | ItemKindId::RIN_INCREASE_DAMAGE
            | ItemKindId::RIN_PROTECTION => self.ring_charge(obj, otyp, 1),
            ItemKindId::RIN_PROTECTION_FROM_SHAPE_CHAN => self.rescham(events),
            // not a ring: C's switch has no other case
            _ => {}
        }
    }

    /// `Ring_on`'s ring of levitation: up into the air unless already
    /// floating.
    fn ring_of_levitation_on(&mut self, obj: ItemId, oldprop: u32, events: &mut Vec<GameEvent>) {
        let w = self.uprop(Prop::Levitation);
        if oldprop == 0 && w.intrinsic == 0 && w.blocked & FROMOUTSIDE == 0 {
            self.float_up(events);
            self.learnring(obj, true);
            if self.levitation() {
                self.spoteffects_here(false, events); // for sinks
            }
        } else {
            self.float_vs_flight();
        }
    }

    /// C `Ring_off(obj)`.
    // C: do_wear.c Ring_off
    pub(crate) fn ring_off(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        self.ring_off_or_gone(obj, false, events);
    }

    /// C `Ring_gone(obj)`: the ring is used up or stolen.
    // C: do_wear.c Ring_gone
    pub(crate) fn ring_gone(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        self.ring_off_or_gone(obj, true, events);
    }

    /// C `Ring_off_or_gone(obj, gone)`: off the hand, then what C undoes.
    // C: do_wear.c Ring_off_or_gone
    fn ring_off_or_gone(&mut self, obj: ItemId, gone: bool, events: &mut Vec<GameEvent>) {
        let mask = WornMask(self.worn.owornmask(obj).bits() & WornMask::W_RING.bits());
        self.worn.takeoff.mask &= !mask.bits();
        // not modelled: impossible("Strange... I didn't know you had that ring."), a debug line
        if gone {
            self.setnotworn_said(obj, events);
        } else {
            let all = self.worn.owornmask(obj);
            self.setworn_said(None, all, events);
        }
        let Some(otyp) = self.otyp(obj) else { return };
        self.ring_off_effect(obj, otyp, mask, events);
    }

    /// `Ring_off_or_gone`'s switch: every C case by name.
    fn ring_off_effect(
        &mut self,
        obj: ItemId,
        otyp: ItemKindId,
        mask: WornMask,
        events: &mut Vec<GameEvent>,
    ) {
        match otyp {
            ItemKindId::RIN_TELEPORTATION
            | ItemKindId::RIN_REGENERATION
            | ItemKindId::RIN_SEARCHING
            | ItemKindId::RIN_HUNGER
            | ItemKindId::RIN_AGGRAVATE_MONSTER
            | ItemKindId::RIN_POISON_RESISTANCE
            | ItemKindId::RIN_FIRE_RESISTANCE
            | ItemKindId::RIN_COLD_RESISTANCE
            | ItemKindId::RIN_SHOCK_RESISTANCE
            | ItemKindId::RIN_CONFLICT
            | ItemKindId::RIN_TELEPORT_CONTROL
            | ItemKindId::RIN_POLYMORPH
            | ItemKindId::RIN_POLYMORPH_CONTROL
            | ItemKindId::RIN_FREE_ACTION
            | ItemKindId::RIN_SLOW_DIGESTION
            | ItemKindId::RIN_SUSTAIN_ABILITY
            | ItemKindId::MEAT_RING => {}
            ItemKindId::RIN_STEALTH => {
                let others = self.uprop(Prop::Stealth).extrinsic & !mask.bits();
                self.toggle_stealth(obj, others, false, events);
            }
            ItemKindId::RIN_WARNING => self.see_monsters(events),
            ItemKindId::RIN_SEE_INVISIBLE => self.ring_see_invisible_off(obj, events),
            ItemKindId::RIN_INVISIBILITY => self.ring_invisibility_off(obj, events),
            ItemKindId::RIN_LEVITATION => {
                if self.uprop(Prop::Levitation).blocked & FROMOUTSIDE == 0 {
                    self.float_down(0, 0, events);
                    if !self.levitation() {
                        self.learnring(obj, true);
                    }
                } else {
                    self.float_vs_flight();
                }
            }
            ItemKindId::RIN_GAIN_STRENGTH
            | ItemKindId::RIN_GAIN_CONSTITUTION
            | ItemKindId::RIN_ADORNMENT
            | ItemKindId::RIN_INCREASE_ACCURACY
            | ItemKindId::RIN_INCREASE_DAMAGE
            | ItemKindId::RIN_PROTECTION => self.ring_charge(obj, otyp, -1),
            // C: no longer protected (a second ring or #wizintrinsic may still protect)
            ItemKindId::RIN_PROTECTION_FROM_SHAPE_CHAN => {
                if !self.protection_from_shape_changers() {
                    self.restartcham();
                }
            }
            // not a ring: C's switch has no other case
            _ => {}
        }
    }

    /// The charged rings' cases of `Ring_on` (`sign` 1) and
    /// `Ring_off_or_gone` (-1): the charge goes to the attribute, to-hit,
    /// damage or AC.
    fn ring_charge(&mut self, obj: ItemId, otyp: ItemKindId, sign: i32) {
        let spe = self.spe(obj);
        match otyp {
            ItemKindId::RIN_GAIN_STRENGTH => self.adjust_attrib(obj, Attr::Str, sign * spe),
            ItemKindId::RIN_GAIN_CONSTITUTION => self.adjust_attrib(obj, Attr::Con, sign * spe),
            ItemKindId::RIN_ADORNMENT => self.adjust_attrib(obj, Attr::Cha, sign * spe),
            ItemKindId::RIN_INCREASE_ACCURACY => self.progress.uhitinc += sign * spe,
            ItemKindId::RIN_INCREASE_DAMAGE => self.progress.udaminc += sign * spe,
            ItemKindId::RIN_PROTECTION => {
                // usually learn enchantment and discover type
                self.learnring(obj, spe != 0);
                if spe != 0 {
                    self.find_ac();
                }
            }
            // only the charged rings come here
            _ => {}
        }
    }

    /// `Ring_on`'s ring of see invisible: an invisible hero sees herself.
    fn ring_see_invisible_on(&mut self, obj: ItemId, oldprop: u32, events: &mut Vec<GameEvent>) {
        // not modelled: set_mimic_blocking and newsym (the map, M8)
        self.see_monsters(events);
        let h_see = self.uprop(Prop::SeeInvis).intrinsic;
        if self.invis() && oldprop == 0 && h_see == 0 && !self.blind() {
            say(events, Messages::transparent_but_there(self.locale));
            self.learnring(obj, true);
        }
    }

    /// `Ring_on`'s ring of invisibility: the hero fades.
    fn ring_invisibility_on(&mut self, obj: ItemId, oldprop: u32, events: &mut Vec<GameEvent>) {
        let w = self.uprop(Prop::Invis);
        if oldprop == 0 && w.intrinsic == 0 && w.blocked == 0 && !self.blind() {
            self.learnring(obj, true);
            // not modelled: newsym
            self.self_invis_message(events);
        }
    }

    /// C `self_invis_message()`.
    // C: potion.c self_invis_message
    pub(crate) fn self_invis_message(&mut self, events: &mut Vec<GameEvent>) {
        let halluc = self.hallucination();
        let text = Messages::self_invis_message(halluc, self.see_invisible(), self.locale);
        say(events, text);
    }

    /// `Ring_off_or_gone`'s ring of see invisible.
    fn ring_see_invisible_off(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        // not modelled: set_mimic_blocking and newsym (the map, M8)
        if !self.see_invisible() {
            self.see_monsters(events); // make invisible monsters go away
        }
        if self.invisible() && !self.blind() {
            say(
                events,
                Messages::suddenly_invisible(true, false, self.locale),
            );
            self.learnring(obj, true);
        }
    }

    /// `Ring_off_or_gone`'s ring of invisibility: the hero shows again.
    fn ring_invisibility_off(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let blocked = self.uprop(Prop::Invis).blocked != 0;
        if !self.invis() && !blocked && !self.blind() {
            // not modelled: newsym
            say(
                events,
                Messages::body_unfades(self.see_invisible(), self.locale),
            );
            self.learnring(obj, true);
        }
    }

    /// C `adjust_attrib(obj, which, val)`: the ring's charge goes to
    /// `ABON(which)`. No change usually means a +0 ring, which the hero
    /// learns unless the attribute is stuck at a limit.
    // C: do_wear.c adjust_attrib
    fn adjust_attrib(&mut self, obj: ItemId, which: Attr, val: i32) {
        let old_attrib = self.acurr(which);
        self.progress.abon[which.index()] += val;
        let observable = old_attrib != self.acurr(which);
        if observable || !self.extremeattr(which) {
            self.learnring(obj, observable);
        }
    }

    /// Whether the attribute's value matches its maximum or minimum.
    // C: attrib.c extremeattr
    fn extremeattr(&self, attrindx: Attr) -> bool {
        let (mut lolimit, mut hilimit) = (3, 25);
        match attrindx {
            Attr::Str => {
                hilimit = 125; // C STR19(25)
                if self.otyp(self.worn.uarmg) == Some(ItemKindId::GAUNTLETS_OF_POWER) {
                    lolimit = hilimit;
                }
            }
            // C u_wield_art(ART_OGRESMASHER)
            Attr::Con => {
                let wep = self.worn.uwep.and_then(|id| self.arena.items.get(id));
                if wep.is_some_and(|w| w.artifact_id.as_deref() == Some("ART_OGRESMASHER")) {
                    lolimit = hilimit;
                }
            }
            Attr::Int | Attr::Wis => {
                if self.otyp(self.worn.uarmh) == Some(ItemKindId::DUNCE_CAP) {
                    (lolimit, hilimit) = (6, 6);
                }
            }
            _ => {}
        }
        let curval = self.acurr(attrindx);
        curval == lolimit || curval == hilimit
    }
}

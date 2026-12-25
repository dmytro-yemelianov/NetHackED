//! The suit, cloak, shirt and shield going on and off: C do_wear.c
//! `Armor_on`/`_off`, `Cloak_on`/`_off`, `Shirt_on`/`_off`,
//! `Shield_on`/`_off`, `dragon_armor_handling`, and `set_wear` for the
//! starting gear.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The `afternmv` C set for armor going on in `slot` (`Armor_on`,
    /// `Helmet_on` ..).
    pub(crate) fn slot_on(&mut self, slot: ArmorSlot, events: &mut Vec<GameEvent>) {
        match slot {
            ArmorSlot::Suit => self.armor_on(events),
            ArmorSlot::Helmet => self.helmet_on(events),
            ArmorSlot::Gloves => self.gloves_on(events),
            ArmorSlot::Boots => self.boots_on(events),
            ArmorSlot::Shield => self.shield_on(),
            ArmorSlot::Cloak => self.cloak_on(events),
            ArmorSlot::Shirt => self.shirt_on(),
        }
    }

    /// The slot's `_off`, as C's `armoroff`, `do_takeoff` and
    /// `remove_worn_item` choose it: a helper of theirs, no port.
    pub(crate) fn slot_off(&mut self, slot: ArmorSlot, events: &mut Vec<GameEvent>) {
        match slot {
            ArmorSlot::Suit => self.armor_off(events),
            ArmorSlot::Helmet => self.helmet_off(events),
            ArmorSlot::Gloves => self.gloves_off(events),
            ArmorSlot::Boots => self.boots_off(events),
            ArmorSlot::Shield => self.shield_off(),
            ArmorSlot::Cloak => self.cloak_off(events),
            ArmorSlot::Shirt => self.shirt_off(),
        }
    }

    /// C `set_wear(obj)`: the `_on` effects of the worn `obj`, or with `None`
    /// those of a new game's starting gear (`gi.initial_don`), the
    /// accessories first.
    // C: do_wear.c set_wear
    pub(crate) fn set_wear(&mut self, obj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        self.worn.takeoff.initial_don = obj.is_none();
        let wanted = |worn: Option<ItemId>| worn.filter(|_| obj.is_none() || worn == obj);
        if let Some(blindf) = wanted(self.worn.ublindf) {
            self.blindf_on(blindf, events);
        }
        for ring in [self.worn.uright, self.worn.uleft] {
            if let Some(ring) = wanted(ring) {
                self.ring_on(ring, events);
            }
        }
        if let Some(amulet) = wanted(self.worn.uamul) {
            self.amulet_on(amulet, events);
        }
        let order = [
            ArmorSlot::Shirt,
            ArmorSlot::Suit,
            ArmorSlot::Cloak,
            ArmorSlot::Boots,
            ArmorSlot::Gloves,
            ArmorSlot::Helmet,
            ArmorSlot::Shield,
        ];
        for slot in order {
            if wanted(self.worn.worn_in(slot)).is_some() {
                self.slot_on(slot, events);
            }
        }
        self.worn.takeoff.initial_don = false;
    }

    /// C `Armor_on`.
    // C: do_wear.c Armor_on
    pub(crate) fn armor_on(&mut self, events: &mut Vec<GameEvent>) {
        let Some(uarm) = self.worn.uarm else {
            return;
        };
        // suit's +/- evident because of status line AC
        self.set_known(uarm);
        self.dragon_armor_handling(Some(uarm), true, true, events);
        // gold dragon scales and scale mail shine when worn
        if self.artifact_light(uarm) && !self.arena.items[uarm].obj.lamplit {
            self.begin_burn(uarm, false, events);
            if !self.blind() {
                let who = self.yname2_observe(uarm);
                let (plural, how) = (self.is_plural(uarm), self.arti_light_description(uarm));
                let line = Messages::begins_to_shine(&who, plural, how, self.locale);
                say(events, &line);
            }
        }
    }

    /// C `Armor_off`.
    // C: do_wear.c Armor_off
    pub(crate) fn armor_off(&mut self, events: &mut Vec<GameEvent>) {
        let otmp = self.worn.uarm;
        let was_arti_light =
            otmp.filter(|&o| self.arena.items[o].obj.lamplit && self.artifact_light(o));
        self.worn.takeoff.mask &= !WornMask::W_ARM.bits();
        self.setworn_said(None, WornMask::W_ARM, events);
        self.worn.takeoff.cancelled_don = false;
        self.shines_no_more(was_arti_light, events);
        self.dragon_armor_handling(otmp, false, true, events);
    }

    /// C `Shirt_on` and `Shield_on`: no effect.
    // C: do_wear.c Shirt_on
    fn shirt_on(&mut self) {
        // shirt's +/- evident because of status line AC
        if let Some(uarmu) = self.worn.uarmu {
            self.set_known(uarmu);
        }
    }

    /// C `Shirt_off`.
    // C: do_wear.c Shirt_off
    fn shirt_off(&mut self) {
        self.worn.takeoff.mask &= !WornMask::W_ARMU.bits();
        self.setworn(None, WornMask::W_ARMU);
    }

    /// C `Shield_on`: no effect.
    // C: do_wear.c Shield_on
    fn shield_on(&mut self) {
        // shield's +/- evident because of status line AC
        if let Some(uarms) = self.worn.uarms {
            self.set_known(uarms);
        }
    }

    /// C `Shield_off`.
    // C: do_wear.c Shield_off
    pub(crate) fn shield_off(&mut self) {
        self.worn.takeoff.mask &= !WornMask::W_ARMS.bits();
        self.setworn(None, WornMask::W_ARMS);
    }

    /// C `Cloak_on`.
    // C: do_wear.c Cloak_on
    pub(crate) fn cloak_on(&mut self, events: &mut Vec<GameEvent>) {
        let Some(uarmc) = self.worn.uarmc else {
            return;
        };
        let oldprop = self.oldprop(uarmc, WornMask::W_ARMC);
        let loc = self.locale;
        match self.otyp(uarmc) {
            Some(K::ELVEN_CLOAK) => self.toggle_stealth(uarmc, oldprop, true, events),
            Some(K::CLOAK_OF_DISPLACEMENT) => {
                self.toggle_displacement(Some(uarmc), oldprop, true, events)
            }
            Some(K::MUMMY_WRAPPING) => {
                if self.h_or_e_invis() && !self.blind() {
                    // not modelled: newsym, the frontends draw every step
                    say(
                        events,
                        Messages::wrapping_visible(true, self.see_invisible(), loc),
                    );
                }
            }
            Some(K::CLOAK_OF_INVISIBILITY) => {
                if oldprop == 0 && self.uprop(Prop::Invis).intrinsic == 0 && !self.blind() {
                    self.makeknown(K::CLOAK_OF_INVISIBILITY);
                    say(
                        events,
                        Messages::suddenly_invisible(true, self.see_invisible(), loc),
                    );
                }
            }
            Some(K::OILSKIN_CLOAK) => {
                // Tobjnam (do_wear.c:366) names it
                self.observe_for_name(uarmc);
                let text = Messages::fits_very_tightly(&self.the_xname(uarmc), loc);
                say(events, &text);
            }
            Some(K::ALCHEMY_SMOCK) => {
                self.hero_props.get_mut(Prop::AcidRes).extrinsic |= WornMask::W_ARMC.bits();
            }
            Some(K::CLOAK_OF_PROTECTION) => self.makeknown(K::CLOAK_OF_PROTECTION),
            // C ORCISH_CLOAK, DWARVISH_CLOAK, CLOAK_OF_MAGIC_RESISTANCE, ROBE, LEATHER_CLOAK
            _ => {}
        }
        // cloak's +/- evident because of status line AC
        self.set_known(uarmc);
    }

    /// C `HInvis || EInvis`.
    fn h_or_e_invis(&self) -> bool {
        let w = self.uprop(Prop::Invis);
        w.intrinsic != 0 || w.extrinsic != 0
    }

    /// C `Cloak_off`.
    // C: do_wear.c Cloak_off
    pub(crate) fn cloak_off(&mut self, events: &mut Vec<GameEvent>) {
        let Some(otmp) = self.worn.uarmc else {
            return;
        };
        let otyp = self.otyp(otmp);
        let oldprop = self.oldprop(otmp, WornMask::W_ARMC);
        self.worn.takeoff.mask &= !WornMask::W_ARMC.bits();
        self.setworn_said(None, WornMask::W_ARMC, events);
        let loc = self.locale;
        match otyp {
            Some(K::ELVEN_CLOAK) => self.toggle_stealth(otmp, oldprop, false, events),
            Some(K::CLOAK_OF_DISPLACEMENT) => {
                self.toggle_displacement(Some(otmp), oldprop, false, events)
            }
            Some(K::MUMMY_WRAPPING) => {
                if self.invis() && !self.blind() {
                    say(
                        events,
                        Messages::wrapping_visible(false, self.see_invisible(), loc),
                    );
                }
            }
            Some(K::CLOAK_OF_INVISIBILITY) => {
                if oldprop == 0 && self.uprop(Prop::Invis).intrinsic == 0 && !self.blind() {
                    self.makeknown(K::CLOAK_OF_INVISIBILITY);
                    say(
                        events,
                        Messages::suddenly_invisible(false, self.see_invisible(), loc),
                    );
                }
            }
            Some(K::ALCHEMY_SMOCK) => {
                self.hero_props.get_mut(Prop::AcidRes).extrinsic &= !WornMask::W_ARMC.bits();
            }
            // C ORCISH_CLOAK, DWARVISH_CLOAK, CLOAK_OF_PROTECTION, CLOAK_OF_MAGIC_RESISTANCE, OILSKIN_CLOAK, ROBE, LEATHER_CLOAK
            _ => {}
        }
    }

    /// C `dragon_armor_handling(otmp, puton, on_purpose)`: what dragon scales
    /// and scale mail give besides their `oc_oprop`.
    // C: do_wear.c dragon_armor_handling
    pub(crate) fn dragon_armor_handling(
        &mut self,
        otmp: Option<ItemId>,
        puton: bool,
        on_purpose: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(otmp) = otmp else {
            return;
        };
        let bit = WornMask::W_ARM.bits();
        let toggle = |w: &mut Self, p: Prop| {
            let e = &mut w.hero_props.get_mut(p).extrinsic;
            *e = if puton { *e | bit } else { *e & !bit };
        };
        match self.otyp(otmp) {
            Some(K::BLACK_DRAGON_SCALES | K::BLACK_DRAGON_SCALE_MAIL) => {
                toggle(self, Prop::DrainRes)
            }
            Some(K::BLUE_DRAGON_SCALES | K::BLUE_DRAGON_SCALE_MAIL) => {
                self.blue_dragon(puton, events)
            }
            Some(K::GREEN_DRAGON_SCALES | K::GREEN_DRAGON_SCALE_MAIL) => {
                toggle(self, Prop::SickRes)
            }
            Some(K::RED_DRAGON_SCALES | K::RED_DRAGON_SCALE_MAIL) => {
                toggle(self, Prop::Infravision);
                self.see_monsters(events);
            }
            Some(K::GOLD_DRAGON_SCALES | K::GOLD_DRAGON_SCALE_MAIL) => {
                self.make_hallucinated_worn(!puton, WornMask::W_ARM, events)
            }
            Some(K::ORANGE_DRAGON_SCALES | K::ORANGE_DRAGON_SCALE_MAIL) => {
                toggle(self, Prop::FreeAction)
            }
            Some(K::YELLOW_DRAGON_SCALES | K::YELLOW_DRAGON_SCALE_MAIL) => {
                toggle(self, Prop::StoneRes);
                if !puton {
                    self.wielding_corpse(self.worn.uwep, Some(otmp), on_purpose, events);
                    self.wielding_corpse(self.worn.uswapwep, Some(otmp), on_purpose, events);
                }
            }
            Some(K::WHITE_DRAGON_SCALES | K::WHITE_DRAGON_SCALE_MAIL) => {
                toggle(self, Prop::SlowDigestion)
            }
            // C: gray and silver dragons give only their oc_oprop
            _ => {}
        }
    }

    /// `dragon_armor_handling` for blue scales: speed.
    fn blue_dragon(&mut self, puton: bool, events: &mut Vec<GameEvent>) {
        let bit = WornMask::W_ARM.bits();
        if puton {
            if !self.very_fast() {
                say(events, Messages::speed_up(false, self.fast(), self.locale));
            }
            self.hero_props.get_mut(Prop::Fast).extrinsic |= bit;
        } else {
            self.hero_props.get_mut(Prop::Fast).extrinsic &= !bit;
            if !self.very_fast() && !self.worn.takeoff.cancelled_don {
                say(events, Messages::slow_down(false, self.locale));
            }
        }
    }

    /// C `make_hallucinated(xtime, TRUE, mask)` (gold dragon scales,
    /// Grayswandir): hallucination resistance from what is worn or wielded,
    /// and C's line when the hero hallucinates.
    // C: potion.c make_hallucinated
    pub(crate) fn make_hallucinated_worn(
        &mut self,
        xtime: bool,
        mask: WornMask,
        events: &mut Vec<GameEvent>,
    ) {
        // C Unaware silences the line
        let talk = !self.unaware();
        let changed = self.hero.afflictions.transient.hallucinating > 0;
        let res = &mut self.hero_props.get_mut(Prop::HallucRes).extrinsic;
        let bit = mask.bits();
        *res = if xtime { *res & !bit } else { *res | bit };
        if changed {
            // in case we're mimicking an orange, or gold
            if !self.hallucination() {
                self.eatmupdate();
            }
            if !self.plight.uswallow {
                self.see_monsters(events);
            }
            if talk {
                let line = Messages::halluc_toggled(xtime, self.blind(), self.locale);
                say(events, line);
            }
        }
    }
}

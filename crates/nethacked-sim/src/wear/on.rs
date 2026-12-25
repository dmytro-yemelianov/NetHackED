//! Putting on: C do_wear.c `dowear`, `accessory_or_armor_on`, `canwearobj`,
//! `already_wearing` and `on_msg`.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::mondata::has_head;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::{an, FormRefusal, Messages};
use nethacked_types::{ItemClass, RingHand};

use super::Ecmd;
use crate::events::GameEvent;
use crate::sight::UTrapType;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// What `accessory_or_armor_on` found the object to be.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Armor,
    Ring,
    Amulet,
    Eyewear,
    Other,
}

impl SimulationWorld {
    /// C `dowear` once `getobj` picked `obj`.
    // C: do_wear.c dowear
    pub(crate) fn dowear(
        &mut self,
        obj: ItemId,
        hand: Option<RingHand>,
        events: &mut Vec<GameEvent>,
    ) -> Ecmd {
        if self.form_wears_no_armor() {
            let line = Messages::form_refusal(FormRefusal::DontBother, self.locale);
            say(events, &line);
            return Ecmd::Ok;
        }
        let w = &self.worn;
        let all = [
            w.uarm, w.uarmu, w.uarmc, w.uarmh, w.uarms, w.uarmg, w.uarmf, w.uleft, w.uright,
            w.uamul, w.ublindf,
        ];
        if all.iter().all(Option::is_some) {
            say(events, Messages::full_complement(self.locale));
            return Ecmd::Ok;
        }
        self.accessory_or_armor_on(obj, hand, events)
    }

    /// Dev staging (`nethacked-agent` `stage`): put `obj` on at once, with no
    /// delay and no message, through the engine's own `canwearobj`,
    /// `setworn` and `_on` functions, then `find_ac`. Armor goes to its slot;
    /// a ring to `hand` (the free hand when `None`); an amulet to the neck.
    /// The sim itself never calls it.
    pub fn don_for_staging(
        &mut self,
        obj: ItemId,
        hand: Option<RingHand>,
    ) -> Result<(), &'static str> {
        let mut events = Vec::new();
        match self.wear_kind(obj) {
            Kind::Armor => {
                let mask = self
                    .canwearobj(obj, &mut events)
                    .ok_or("that armor cannot be worn now")?;
                let slot = self.armcat(obj).ok_or("not armor")?;
                self.setworn_said(Some(obj), mask, &mut events);
                self.slot_on(slot, &mut events);
            }
            Kind::Ring => {
                let hand = hand.or(Some(RingHand::Left));
                let mask = self
                    .ring_on_checks(hand, &mut events)
                    .map_err(|_| "no free ring finger")?;
                self.setworn_said(Some(obj), mask, &mut events);
                self.ring_on(obj, &mut events);
            }
            Kind::Amulet if self.worn.uamul.is_none() => self.amulet_on(obj, &mut events),
            Kind::Amulet => return Err("an amulet is already worn"),
            Kind::Eyewear | Kind::Other => return Err("that item cannot be worn"),
        }
        self.find_ac();
        Ok(())
    }

    /// C `already_wearing(cc)`: `None` is C's `c_that_`.
    pub(crate) fn already_wearing(&self, cc: Option<&str>, events: &mut Vec<GameEvent>) {
        say(events, &Messages::already_wearing(cc, self.locale));
    }

    fn wear_kind(&self, obj: ItemId) -> Kind {
        let otyp = self.otyp(obj);
        match self.oclass(obj) {
            Some(ItemClass::Armor) => Kind::Armor,
            Some(ItemClass::Ring) => Kind::Ring,
            _ if otyp == Some(K::MEAT_RING) => Kind::Ring,
            Some(ItemClass::Amulet) => Kind::Amulet,
            _ if matches!(otyp, Some(K::BLINDFOLD | K::TOWEL | K::LENSES)) => Kind::Eyewear,
            _ => Kind::Other,
        }
    }

    /// C `accessory_or_armor_on(obj)`: the slot rules, then the armor goes
    /// on with its delay, or the accessory with its `_on`.
    // C: do_wear.c accessory_or_armor_on
    pub(crate) fn accessory_or_armor_on(
        &mut self,
        obj: ItemId,
        hand: Option<RingHand>,
        events: &mut Vec<GameEvent>,
    ) -> Ecmd {
        let worn = WornMask::W_ACCESSORY | WornMask::W_ARMOR;
        if self.worn.owornmask(obj).intersects(worn) {
            self.already_wearing(None, events);
            return Ecmd::Ok;
        }
        let kind = self.wear_kind(obj);
        let mask = if kind == Kind::Armor {
            let Some(mask) = self.canwearobj(obj, events) else {
                return Ecmd::Ok;
            };
            // not modelled: the helm of opposite alignment refused in the quest dungeon, "You narrowly avoid losing all chance at your goal." (M8)
            mask
        } else {
            match self.accessory_on_checks(obj, kind, hand, events) {
                Ok(mask) => mask,
                Err(res) => return res,
            }
        };
        if !self.retouch_object(&mut Some(obj), false, events) {
            return Ecmd::Time; // costs a turn even though it didn't get worn
        }
        match kind {
            Kind::Armor => self.don_armor(obj, mask, events),
            Kind::Ring => {
                self.setworn_said(Some(obj), mask, events);
                self.ring_on(obj, events);
                if self.worn.owornmask(obj).bits() != 0 {
                    self.on_msg(obj, events);
                }
            }
            Kind::Amulet => self.amulet_on(obj, events),
            Kind::Eyewear => self.blindf_on(obj, events),
            Kind::Other => {}
        }
        Ecmd::Time
    }

    /// `accessory_or_armor_on`'s armor: `setworn`, `afternmv` and the delay
    /// (`nomul(-oc_delay)`), or at once `unmul("")` and `on_msg`.
    fn don_armor(&mut self, obj: ItemId, mask: WornMask, events: &mut Vec<GameEvent>) {
        if self.worn.owornmask(obj).intersects(WornMask::W_WEAPONS) {
            self.remove_worn_item(obj, false, events);
        }
        // not modelled: gw.wasinwater, water walking boots put on in water (M7)
        self.setworn_said(Some(obj), mask, events);
        events.push(GameEvent::DressingStarted {
            item: obj,
            putting_on: true,
        });
        let delay = self.oc_delay(obj);
        self.start_dressing(obj, true, delay);
        if delay == 0 {
            self.unmul("", events);
            self.on_msg(obj, events);
        }
        self.worn.takeoff.mask = 0;
        self.worn.takeoff.what = 0;
    }

    /// `accessory_or_armor_on`'s checks for a ring, an amulet or eyewear:
    /// the slot to fill, or the command's result.
    fn accessory_on_checks(
        &mut self,
        obj: ItemId,
        kind: Kind,
        hand: Option<RingHand>,
        events: &mut Vec<GameEvent>,
    ) -> Result<WornMask, Ecmd> {
        match kind {
            Kind::Ring => self.ring_on_checks(hand, events),
            Kind::Amulet if self.worn.uamul.is_some() => {
                self.already_wearing(Some("an amulet"), events);
                Err(Ecmd::Ok)
            }
            Kind::Amulet => Ok(WornMask::W_AMUL),
            Kind::Eyewear => self.eyewear_on_checks(obj, events),
            _ => {
                say(events, Messages::cant_wear_that(self.locale));
                Err(Ecmd::Ok)
            }
        }
    }

    /// The ring's hand (C's question, `hand` its answer; `None` is an
    /// escape) and what keeps it off: slippery or cursed gloves, a welded
    /// weapon in that hand.
    fn ring_on_checks(
        &mut self,
        hand: Option<RingHand>,
        events: &mut Vec<GameEvent>,
    ) -> Result<WornMask, Ecmd> {
        let loc = self.locale;
        if !self.form_wears_rings() {
            let line = Messages::form_refusal(FormRefusal::RingWontStick, loc);
            say(events, &line);
            return Err(Ecmd::Ok);
        }
        let (left, right) = (self.worn.uleft, self.worn.uright);
        if left.is_some() && right.is_some() {
            let (ring, finger) = self.ring_finger();
            let line = Messages::no_more_ring_fingers(ring, &makeplural(finger), loc);
            say(events, &line);
            return Err(Ecmd::Ok);
        }
        let mask = match (left, right, hand) {
            (Some(_), _, _) => WornMask::W_RINGR,
            (_, Some(_), _) => WornMask::W_RINGL,
            (_, _, None) => return Err(Ecmd::Ok),
            (_, _, Some(RingHand::Left)) => WornMask::W_RINGL,
            (_, _, Some(RingHand::Right)) => WornMask::W_RINGR,
        };
        if let Some(gloves) = self.worn.uarmg {
            if self.uprop(nethacked_data::Prop::Glib).intrinsic != 0 {
                let name = self.gloves_simple_name(Some(gloves));
                say(events, &Messages::gloves_slippery_for_ring(name, loc));
                return Err(Ecmd::Time);
            }
            if self.is_cursed(gloves) {
                // uses a move iff we learned gloves are cursed
                let res = !self.bknown(gloves);
                self.set_bknown(gloves, true);
                say(events, Messages::gloves_cursed_for_ring(loc));
                return Err(if res { Ecmd::Time } else { Ecmd::Ok });
            }
        }
        // C: (mask == RIGHT_RING && URIGHTY) || (mask == LEFT_RING && ULEFTY)
        let weapon_hand = match self.lefty() {
            false => mask == WornMask::W_RINGR,
            true => mask == WornMask::W_RINGL,
        };
        let uwep = self.worn.uwep;
        // check this before calling welded()
        let res = uwep.is_some_and(|w| !self.bknown(w));
        if (weapon_hand || self.bimanual(uwep)) && self.welded_learn(uwep) {
            // uses a move iff we learned weapon is cursed
            let hand = match self.bimanual(uwep) {
                true => self.hands_word(),
                false => self.body_part(self.player_id, Part::Hand).into(),
            };
            say(events, &Messages::cannot_free_weapon_hand(&hand, loc));
            return Err(if res { Ecmd::Time } else { Ecmd::Ok });
        }
        Ok(mask)
    }

    /// Eyewear needs the face free.
    fn eyewear_on_checks(
        &mut self,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Result<WornMask, Ecmd> {
        if self.youmonst_data().is_some_and(|d| !has_head(d)) {
            let what = self.ansimpleoname(obj);
            let line = Messages::form_refusal(FormRefusal::NoHead(&what), self.locale);
            say(events, &line);
            return Err(Ecmd::Ok);
        }
        let Some(cur) = self.worn.ublindf else {
            return Ok(WornMask::W_TOOL);
        };
        let new = self.otyp(obj);
        match self.otyp(cur) {
            Some(K::TOWEL) => {
                let face = self.body_part(self.player_id, Part::Face);
                say(events, &Messages::face_covered_by_towel(face, self.locale))
            }
            Some(K::BLINDFOLD) if new == Some(K::LENSES) => say(
                events,
                &Messages::already_wearing2("lenses", "a blindfold", self.locale),
            ),
            Some(K::BLINDFOLD) => self.already_wearing(Some("a blindfold"), events),
            Some(K::LENSES) if new == Some(K::BLINDFOLD) => {
                let text = Messages::already_wearing2("a blindfold", "some lenses", self.locale);
                say(events, &text)
            }
            Some(K::LENSES) => self.already_wearing(Some("some lenses"), events),
            _ => self.already_wearing(Some("something"), events),
        }
        Err(Ecmd::Ok)
    }

    /// C `obj->cursed`.
    pub(crate) fn is_cursed(&self, obj: ItemId) -> bool {
        self.arena
            .items
            .get(obj)
            .is_some_and(|i| i.buc == nethacked_types::Buc::Cursed)
    }

    /// C `on_msg(otmp)`: a ring or an amulet shows its inventory line, other
    /// things "You are now wearing <it>."
    // C: do_wear.c on_msg
    pub(crate) fn on_msg(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let mask = self.worn.owornmask(otmp);
        // C flags.verbose holds: eyewear is not listed here
        if mask.intersects(WornMask::W_RING | WornMask::W_AMUL) {
            // C invent.c prinv: one port, given doname's slot phrase
            let phrase = self.slot_phrase(otmp);
            let line = self.prinv(None, otmp, Some(phrase), 0);
            say(events, &line);
            return;
        }
        let towel = self.otyp(otmp) == Some(K::TOWEL);
        // xname (do_wear.c:91) names it
        self.observe_for_name(otmp);
        say(
            events,
            &Messages::now_wearing(&self.an_xname(otmp), towel, self.locale),
        );
    }

    /// C `canwearobj(otmp, &mask, TRUE)`: the slot the armor would fill, or
    /// `None` with C's reason.
    // C: do_wear.c canwearobj
    pub(crate) fn canwearobj(
        &mut self,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Option<WornMask> {
        let slot = self.armcat(otmp)?;
        if let Some(why) = self.form_refuses_armor(otmp, slot) {
            say(events, &Messages::form_refusal(why, self.locale));
            return None;
        }
        if self.worn.owornmask(otmp).intersects(WornMask::W_ARMOR) {
            self.already_wearing(None, events);
            return None;
        }
        let uwep = self.worn.uwep;
        let body = matches!(slot, ArmorSlot::Suit | ArmorSlot::Shirt);
        if self.welded_learn(uwep) && self.bimanual(uwep) && body {
            let what = self.sword_or_weapon();
            say(events, &Messages::cannot_while_holding(what, self.locale));
            return None;
        }
        let text = self.slot_refusal(otmp, slot);
        match text {
            Some(text) => {
                say(events, &text);
                None
            }
            None => Some(crate::worn::armor_mask(slot)),
        }
    }

    /// `canwearobj`'s rules for the armor's category: C's text when it
    /// cannot go on.
    fn slot_refusal(&mut self, otmp: ItemId, slot: ArmorSlot) -> Option<String> {
        let w = &self.worn;
        let loc = self.locale;
        let already = |cc: &str| Some(Messages::already_wearing(Some(cc), loc));
        let form = || {
            let why = self.form_refuses_slot(otmp, slot)?;
            Some(Messages::form_refusal(why, loc))
        };
        match slot {
            ArmorSlot::Helmet => {
                let worn = w.uarmh.map(|helm| an(self.helm_simple_name(helm)));
                worn.map_or_else(form, |helm| already(&helm))
            }
            ArmorSlot::Shield => self.shield_refusal(),
            ArmorSlot::Boots => (w.uarmf.and(already("boots")))
                .or_else(form)
                .or_else(|| self.held_foot_refusal()),
            ArmorSlot::Gloves => self.gloves_refusal(otmp),
            ArmorSlot::Shirt if w.uarmu.is_some() => already("a shirt"),
            ArmorSlot::Shirt if w.uarm.is_some() && w.uarmc.is_none() => {
                Some(Messages::cant_wear_over("armor", loc))
            }
            ArmorSlot::Shirt => w
                .uarmc
                .map(|c| Messages::cant_wear_over(self.cloak_simple_name(Some(c)), loc)),
            ArmorSlot::Cloak => w
                .uarmc
                .and_then(|c| already(&an(self.cloak_simple_name(Some(c))))),
            ArmorSlot::Suit if w.uarmc.is_some() => Some(Messages::armor_over_cloak(
                self.cloak_simple_name(w.uarmc),
                loc,
            )),
            ArmorSlot::Suit => w.uarm.and(already("some armor")),
        }
    }

    /// `canwearobj` of boots: what holds her in place holds her feet.
    // C: do_wear.c canwearobj
    pub(super) fn held_foot_refusal(&self) -> Option<String> {
        if self.plight.utrap == 0 {
            return None;
        }
        let foot = self.body_part(self.player_id, Part::Foot);
        let held = match self.plight.utraptype {
            UTrapType::BearTrap => Messages::foot_is_trapped(foot, self.locale),
            UTrapType::InFloor | UTrapType::Lava => {
                let what = self.surface(self.hero_coord());
                Messages::feet_are_stuck(&makeplural(foot), what, self.locale)
            }
            UTrapType::BuriedBall => {
                let leg = self.body_part(self.player_id, Part::Leg);
                Messages::leg_on_buried_ball(leg, self.locale)
            }
            _ => return None,
        };
        Some(held)
    }

    fn shield_refusal(&self) -> Option<String> {
        let loc = self.locale;
        let uwep = self.worn.uwep;
        if self.worn.uarms.is_some() {
            Some(Messages::already_wearing(Some("a shield"), loc))
        } else if uwep.is_some() && self.bimanual(uwep) {
            let what = self.sword_axe_or_weapon();
            Some(Messages::shield_while_two_handed(what, loc))
        } else if self.worn.twoweap {
            Some(Messages::shield_while_two_weapons(loc).into())
        } else {
            None
        }
    }

    fn gloves_refusal(&mut self, otmp: ItemId) -> Option<String> {
        let loc = self.locale;
        if self.worn.uarmg.is_some() {
            Some(Messages::already_wearing(Some("gloves"), loc))
        } else if self.welded_learn(self.worn.uwep) {
            Some(Messages::gloves_over_weapon(self.sword_or_weapon(), loc))
        } else if self.uprop(nethacked_data::Prop::Glib).intrinsic != 0 {
            let gloves = self.gloves_simple_name(Some(otmp));
            let fingers = makeplural(self.ring_finger().1);
            Some(Messages::too_slippery_to_pull_on(&fingers, gloves, loc))
        } else {
            None
        }
    }
}

//! The scroll of charging (read.c `seffect_charging`) and what it does to a
//! wand, a ring or a tool (`recharge`, `stripspe`).

use nethacked_core::artifacts_wands::{recharge_needs_explosion_roll, recharge_wand};
use nethacked_core::Reply;
use nethacked_data::{item_skill_id, WornMask};
use nethacked_i18n::{GlowColor, RechargeGlow};
use nethacked_types::{RechargeResult, WandCharges};

use super::*;
use crate::attributes::Attr;
use crate::question::{Chosen, GetobjOk, PendingQuestion, CHARGE};
use crate::shk::{COST_DECHNT, COST_UNCHRG};
use crate::weapon::is_weptool;
use crate::wish::SPE_LIM;
use crate::world::EXPLODING_RING_KILLER;

impl SimulationWorld {
    /// The effect of `sobj`, a scroll of charging the engine has used up: a
    /// confused reader is charged herself, any other is asked what to charge.
    // C: read.c seffect_charging
    pub(super) fn seffect_charging(&mut self, sobj: &ItemRecord, events: &mut Vec<GameEvent>) {
        self.exercise(Attr::Wis, true, events); // seffects, just for trying
        if self.confusion() {
            let discharged = sobj.buc == Buc::Cursed;
            say(events, Messages::you_feel_charged(discharged, self.locale));
            if discharged {
                self.player_pw = 0;
                return;
            }
            let dice = if sobj.buc == Buc::Blessed { 6 } else { 4 };
            self.player_pw += self.d(dice, 4);
            // over the maximum it raises that, else it is restored to it
            self.player_max_pw = self.player_max_pw.max(self.player_pw);
            self.player_pw = self.player_max_pw;
            return;
        }
        self.charging_scroll_shown(sobj, events);
        self.ask_charge(sobj.buc);
    }

    /// The object the scroll charges. A letter she has not is asked again; the
    /// scroll is gone whatever she says.
    // C: read.c seffect_charging
    pub(crate) fn answer_charge(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Charge(q)) = self.pending.take() else {
            return events;
        };
        match self.getobj_answer(&CHARGE, &reply, &mut events) {
            Chosen::Again => {
                self.pending = Some(PendingQuestion::Charge(q));
                return events;
            }
            Chosen::Object(obj) => self.recharge(obj, q.scroll, &mut events),
            Chosen::Gold => say(&mut events, Messages::feeling_of_loss(self.locale)),
            Chosen::Nothing => {}
        }
        self.scheduler.hero_act(q.spent);
        events
    }

    /// C `charge_ok(obj)`: what a scroll of charging may be used on.
    // C: read.c charge_ok
    pub fn charge_ok(&self, obj: ItemId) -> GetobjOk {
        let (item, otyp) = (&self.arena.items[obj], self.otyp(obj));
        let known = item.obj.dknown && otyp.is_some_and(|o| self.oc_name_known(o));
        let charged = self.oc_charged(otyp);
        match item.class {
            ItemClass::Wand => GetobjOk::Suggest,
            ItemClass::Ring if charged && known => GetobjOk::Suggest,
            // specific check before general tools
            class if is_weptool(class, otyp.and_then(item_skill_id)) => GetobjOk::Exclude,
            ItemClass::Tool => match otyp {
                // tools that aren't oc_charged but can still be recharged
                Some(K::BRASS_LANTERN | K::OIL_LAMP) => GetobjOk::Suggest,
                // only list magic lamps if they are not identified yet
                Some(K::MAGIC_LAMP) if !self.oc_name_known(K::MAGIC_LAMP) => GetobjOk::Suggest,
                // chargeable tools only if discovered, to prevent leaking info
                _ if charged && known => GetobjOk::Suggest,
                _ if charged => GetobjOk::Downplay,
                _ => GetobjOk::Exclude,
            },
            // selectable even so for "feeling of loss" message
            _ => GetobjOk::ExcludeSelectable,
        }
    }

    /// `recharge` of `obj` by a scroll of blessing `scroll`.
    // C: read.c recharge
    pub(crate) fn recharge(&mut self, obj: ItemId, scroll: Buc, events: &mut Vec<GameEvent>) {
        let class = self.arena.items[obj].class;
        let charged = self.oc_charged(self.otyp(obj));
        match class {
            ItemClass::Wand => self.recharge_wand(obj, scroll, events),
            ItemClass::Ring if charged => self.recharge_ring(obj, scroll, events),
            ItemClass::Tool => {
                let rechrg = self.arena.items[obj].recharged;
                // tools don't have a limit, but the counter used does
                if charged && rechrg < 7 {
                    self.arena.items[obj].recharged += 1;
                }
                self.recharge_tool(obj, scroll, rechrg != 0, events);
            }
            _ => say(events, Messages::feeling_of_loss(self.locale)),
        }
        // prevent enchantment from getting out of range (cap_spe)
        if self.arena.items.contains_key(obj) {
            self.set_spe(obj, self.spe(obj).clamp(-SPE_LIM, SPE_LIM));
        }
    }

    /// C `stripspe(obj)`: a cursed scroll drains the charges.
    // C: read.c stripspe
    fn stripspe(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.arena.items[obj].buc == Buc::Blessed || self.spe(obj) <= 0 {
            say(events, Messages::nothing_happens(self.locale));
            return;
        }
        // order matters: message, shop handling, actual transformation
        self.vibrates_briefly(obj, events);
        self.costly_alteration(obj, COST_UNCHRG, events);
        let lamp = matches!(self.otyp(obj), Some(K::OIL_LAMP | K::BRASS_LANTERN));
        let item = &mut self.arena.items[obj];
        item.enchantment = 0;
        if lamp {
            item.obj.age = 0;
        }
    }

    /// `recharge`'s wands: one charged before may explode.
    // C: read.c recharge
    fn recharge_wand(&mut self, obj: ItemId, scroll: Buc, events: &mut Vec<GameEvent>) {
        let wand = &mut self.arena.items[obj];
        // undo any prior cancellation, even when is_cursed
        wand.enchantment = wand.enchantment.max(0);
        let blessed = wand.buc == Buc::Blessed;
        let charges = wand.enchantment as u32;
        let recharges = u32::from(wand.recharged);
        let otyp = self.otyp(obj);
        let is_wishing = otyp == Some(K::WAN_WISHING);
        let def = otyp.and_then(|k| self.ruleset.item_by_id(k));
        let lim: u32 = match def.is_some_and(|d| self.wand_is_nodir(d)) {
            _ if is_wishing => 1,
            true => 15,
            false => 8,
        };
        let roll_343 = match recharge_needs_explosion_roll(recharges, is_wishing) {
            true => self.rn2(343),
            false => 0,
        };
        // rn1(5, lim + 1 - 5) and, uncursed, rnd of it: only for one that did not explode
        let explodes = recharges > 0 && (is_wishing || recharges.pow(3) > roll_343);
        let draws = !explodes && lim > 1 && scroll != Buc::Cursed;
        let rn5 = if draws { self.rn2(5) } else { 0 };
        let rnd_roll = match draws && scroll == Buc::Uncursed {
            true => self.rnd(lim - 4 + rn5),
            false => 1,
        };
        let state = WandCharges { charges, recharges };
        let result = recharge_wand(
            state, scroll, lim, is_wishing, blessed, roll_343, rn5, rnd_roll,
        );
        let RechargeResult::Success(now) = result else {
            let chg = self.rnd(lim);
            self.wand_explode(obj, chg, events);
            return;
        };
        self.arena.items[obj].recharged = now.recharges.min(u8::MAX.into()) as u8;
        if scroll == Buc::Cursed {
            self.stripspe(obj, events);
            return;
        }
        self.set_spe(obj, now.charges as i32);
        let glow = match lim {
            1 => RechargeGlow::Feebly(GlowColor::Blue),
            _ if now.charges >= lim => RechargeGlow::For(GlowColor::Blue),
            _ => RechargeGlow::Briefly,
        };
        self.recharge_glows(obj, glow, events);
    }

    /// C `wand_explode(obj, chg)`: d(spe + chg, k), at least two dice. No
    /// `chg` is a wand zapped or engraved with, that explodes suddenly.
    // C: read.c wand_explode
    pub(crate) fn wand_explode(&mut self, obj: ItemId, chg: u32, events: &mut Vec<GameEvent>) {
        let suddenly = chg == 0;
        let chg = if suddenly { 2 } else { chg };
        let dice = nethacked_core::artifacts_wands::wand_explode_dice(self.spe(obj), chg);
        let k = nethacked_data::wand_explode_die_size(self.otyp(obj));
        let dmg = self.d(dice, k) as i32;
        if suddenly {
            let whose = self.yname2_observe(obj);
            say(
                events,
                &Messages::wand_suddenly_explodes(&whose, self.locale),
            );
        } else {
            self.overcharged_explodes(obj, events);
        }
        self.useup(obj); // C marks it in_use, in case losehp is fatal
        let dmg = crate::world::maybe_half_phys(dmg, self.half_physical_damage());
        let killer = Killer::an(crate::world::EXPLODING_WAND_KILLER);
        self.losehp(dmg, killer, events);
        self.exercise(Attr::Str, false, events); // obscure side-effect
    }

    /// `recharge`'s rings: one of a high or a very low enchantment explodes.
    /// Charging does not affect the ring's curse or blessing.
    // C: read.c recharge
    fn recharge_ring(&mut self, obj: ItemId, scroll: Buc, events: &mut Vec<GameEvent>) {
        let s = match scroll {
            Buc::Blessed => self.rnd(3) as i32,
            Buc::Cursed => -(self.rnd(2) as i32),
            Buc::Uncursed => 1,
        };
        let worn = WornMask(self.owornmask(obj).bits() & WornMask::W_RING.bits());
        let is_on = worn != WornMask(0);
        let loc = self.locale;
        // destruction depends on current state, not adjustment
        if self.spe(obj) > self.rn2(7) as i32 || self.spe(obj) <= -5 {
            let who = self.yobjnam2_observe(obj, None);
            let plural = self.is_plural(obj);
            say(events, &Messages::ring_pulsates(&who, plural, loc));
            if is_on {
                self.ring_gone(obj, events);
            }
            let s = self.rnd(3 * self.spe(obj).unsigned_abs()) as i32; // amount of damage
            self.useup(obj);
            let dmg = crate::world::maybe_half_phys(s, self.half_physical_damage());
            self.losehp(dmg, Killer::an(EXPLODING_RING_KILLER), events);
            return;
        }
        let who = self.yname2_observe(obj);
        say(events, &Messages::ring_spins(&who, s < 0, loc));
        if s < 0 {
            self.costly_alteration(obj, COST_DECHNT, events);
        }
        // cause attributes and/or properties to be updated
        if is_on {
            self.ring_off(obj, events);
        }
        self.set_spe(obj, self.spe(obj) + s); // update the ring while it's off
        if is_on {
            self.setworn_said(Some(obj), worn, events);
            self.ring_on(obj, events);
        }
        if s > 0 && self.arena.items[obj].obj.unpaid {
            self.alter_cost(obj, 0);
        }
    }

    /// `recharge`'s switch over the tools; `before`: it was charged before.
    // C: read.c recharge
    fn recharge_tool(
        &mut self,
        obj: ItemId,
        scroll: Buc,
        before: bool,
        events: &mut Vec<GameEvent>,
    ) {
        match self.otyp(obj) {
            Some(K::OIL_LAMP | K::BRASS_LANTERN) => self.recharge_lamp(obj, scroll, events),
            Some(K::CRYSTAL_BALL) => self.recharge_ball(obj, scroll, events),
            Some(
                K::BELL_OF_OPENING
                | K::MAGIC_MARKER
                | K::TINNING_KIT
                | K::EXPENSIVE_CAMERA
                | K::HORN_OF_PLENTY
                | K::BAG_OF_TRICKS
                | K::CAN_OF_GREASE
                | K::MAGIC_FLUTE
                | K::MAGIC_HARP
                | K::FROST_HORN
                | K::FIRE_HORN
                | K::DRUM_OF_EARTHQUAKE,
            ) if scroll == Buc::Cursed => self.stripspe(obj, events),
            Some(K::BELL_OF_OPENING) => {
                let gain = match scroll {
                    Buc::Blessed => self.rnd(3) as i32,
                    _ => 1,
                };
                self.set_spe(obj, (self.spe(obj) + gain).min(5));
            }
            Some(K::MAGIC_MARKER) if before => self.dried_out_marker(obj, events),
            Some(K::MAGIC_MARKER | K::TINNING_KIT | K::EXPENSIVE_CAMERA) => {
                self.recharge_marker(obj, scroll, events);
            }
            Some(K::HORN_OF_PLENTY | K::BAG_OF_TRICKS | K::CAN_OF_GREASE) => {
                let gain = match scroll {
                    Buc::Blessed if self.spe(obj) <= 10 => self.rn1(10, 6),
                    Buc::Blessed => self.rn1(5, 6),
                    _ => self.rn1(5, 2),
                };
                self.gains_charges(obj, scroll, gain, 50, events);
            }
            Some(
                K::MAGIC_FLUTE
                | K::MAGIC_HARP
                | K::FROST_HORN
                | K::FIRE_HORN
                | K::DRUM_OF_EARTHQUAKE,
            ) => {
                let gain = match scroll {
                    Buc::Blessed => self.d(2, 4),
                    _ => self.rnd(4),
                };
                self.gains_charges(obj, scroll, gain as i32, 20, events);
            }
            _ => say(events, Messages::feeling_of_loss(self.locale)),
        }
    }

    /// A marker recharged before takes no more.
    // C: part of recharge (read.c)
    fn dried_out_marker(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        self.arena.items[obj].recharged = 1; // override increment done above
        let line = match self.spe(obj) < 3 {
            true => Messages::marker_dried_out(self.locale),
            false => Messages::nothing_happens(self.locale),
        };
        say(events, line);
    }

    /// `gain` more charges, `most` at most: blue by a blessed scroll.
    // C: part of recharge (read.c)
    fn gains_charges(
        &mut self,
        obj: ItemId,
        scroll: Buc,
        gain: i32,
        most: i32,
        events: &mut Vec<GameEvent>,
    ) {
        self.set_spe(obj, (self.spe(obj) + gain).min(most));
        let glow = match scroll {
            Buc::Blessed => RechargeGlow::For(GlowColor::Blue),
            _ => RechargeGlow::Briefly,
        };
        self.recharge_glows(obj, glow, events);
    }

    /// `recharge`'s marker, tinning kit and camera: up to 50, or more by a
    /// blessed scroll.
    // C: part of recharge (read.c)
    fn recharge_marker(&mut self, obj: ItemId, scroll: Buc, events: &mut Vec<GameEvent>) {
        let blessed = scroll == Buc::Blessed;
        let n = match blessed {
            true => self.rn1(16, 15),  // 15..30
            false => self.rn1(11, 10), // 10..20
        };
        let (now, color) = match (self.spe(obj) + n, blessed) {
            (..=50, true) => (50, GlowColor::Blue),
            (..=75, true) => (75, GlowColor::Blue),
            (more, true) => (more.min(127), GlowColor::Blue),
            (..=50, false) => (50, GlowColor::White),
            (more, false) => (more.min(SPE_LIM), GlowColor::White),
        };
        self.set_spe(obj, now);
        self.recharge_glows(obj, RechargeGlow::For(color), events);
    }

    /// `recharge`'s oil lamp and brass lantern: fuel.
    // not modelled: the fuel and the timer of `end_burn` as a cursed scroll puts the lamp out (M7)
    // C: read.c recharge
    fn recharge_lamp(&mut self, obj: ItemId, scroll: Buc, events: &mut Vec<GameEvent>) {
        if scroll == Buc::Cursed {
            self.stripspe(obj, events);
            if self.arena.items[obj].obj.lamplit {
                if !self.blind() {
                    let who = self.tobjnam_observe(obj, None);
                    let plural = self.is_plural(obj);
                    say(events, &Messages::lamp_goes_out(&who, plural, self.locale));
                }
                self.arena.items[obj].obj.lamplit = false;
            }
            return;
        }
        let item = &mut self.arena.items[obj];
        item.enchantment = 1;
        let glow = match scroll {
            Buc::Blessed => {
                item.obj.age = 1500;
                RechargeGlow::For(GlowColor::Blue)
            }
            _ => {
                item.obj.age = (item.obj.age + 750).min(1500);
                RechargeGlow::Briefly
            }
        };
        self.recharge_glows(obj, glow, events);
    }

    /// `recharge`'s crystal ball, whose curse or blessing follows the scroll.
    // C: part of recharge (read.c)
    fn recharge_ball(&mut self, obj: ItemId, scroll: Buc, events: &mut Vec<GameEvent>) {
        if self.spe(obj) == -1 {
            self.set_spe(obj, 0); // like wands, first uncancel
        }
        let (spe, buc) = (self.spe(obj), self.arena.items[obj].buc);
        match scroll {
            Buc::Cursed => {
                if buc == Buc::Cursed {
                    self.vibrates_briefly(obj, events);
                } else {
                    self.recharge_glows(obj, RechargeGlow::For(GlowColor::Black), events);
                    self.curse(obj);
                }
                if spe > 0 {
                    self.costly_alteration(obj, COST_UNCHRG, events);
                }
                self.set_spe(obj, 0);
            }
            Buc::Blessed => {
                self.set_spe(obj, 7);
                let color = match buc {
                    Buc::Blessed => GlowColor::Blue,
                    _ => GlowColor::LightBlue,
                };
                self.recharge_glows(obj, RechargeGlow::For(color), events);
                self.bless(obj);
            }
            Buc::Uncursed if spe < 7 || buc == Buc::Cursed => {
                let n = self.rnd(2) as i32;
                self.set_spe(obj, (spe + n).min(7));
                let glow = match buc {
                    Buc::Cursed => RechargeGlow::For(GlowColor::Amber),
                    _ => RechargeGlow::Briefly,
                };
                self.recharge_glows(obj, glow, events);
                self.uncurse(obj);
            }
            Buc::Uncursed => say(events, Messages::nothing_happens(self.locale)),
        }
    }
}

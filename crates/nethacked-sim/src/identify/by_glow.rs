//! The scrolls of enchant weapon, enchant armor and charging show
//! themselves by a glow (C `wield.c` `chwepon`, `read.c`
//! `seffect_enchant_armor`, `recharge`), or by a `strange_feeling`
//! (`potion.c`) when there is nothing to enchant.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_core::EnchantOutcome;
use nethacked_data::{item_skill_id, ItemKindId as K};
use nethacked_i18n::{objnam, ArmorGlow, Messages, RechargeGlow};
use nethacked_types::{Buc, ItemClass};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::weapon::is_weptool;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `is_plural(obj)`.
    // C: obj.h is_plural
    pub(crate) fn is_plural(&self, id: ItemId) -> bool {
        objnam::is_plural(&self.obj_view_unobserved(id), self.whose(id))
    }

    /// `strange_feeling`: `txt`, unless the hero is still a beginner; then
    /// she may call the object `obj`, which the engine has used up.
    // C: potion.c strange_feeling
    pub(crate) fn strange_feeling(
        &mut self,
        obj: &ItemRecord,
        txt: &str,
        events: &mut Vec<GameEvent>,
    ) {
        // C: exper.c more_experienced, which clears flags.beginner
        let wizard = self.role_is(nethacked_data::RoleId::Wizard);
        let beginner = self.progress.urexp < if wizard { 1000 } else { 2000 };
        if beginner {
            let halluc = self.hallucination();
            say(events, Messages::strange_feeling(halluc, self.locale));
        } else {
            say(events, txt);
        }
        self.trycall_used(obj);
    }

    /// `seffect_enchant_weapon`, with the draws of C in C's order.
    // C: read.c seffect_enchant_weapon
    pub(crate) fn seffect_enchant_weapon(
        &mut self,
        sobj: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) {
        // not modelled: a confused reading, which proofs the weapon, with its
        // costly_alteration(uwep, COST_DEGRD) when a cursed one unproofs it
        // (read.c:1659-1662) (M7)
        let spe = |w: &Self, id| w.arena.items.get(id).map_or(0, |i| i.enchantment);
        let uwep = self.uwep().map(|id| (id, spe(self, id)));
        let gain_roll = match uwep {
            Some((_, spe)) => self.draw_enchant(nethacked_core::weapon_gain_draw(spe, sobj.buc)),
            None => 0,
        };
        let Some((uwep, spe)) = uwep.filter(|(id, _)| self.is_weapon(*id)) else {
            self.chwepon_no_weapon(sobj, events);
            return;
        };
        let evaporates = nethacked_core::weapon_evaporation_draw(spe, sobj.buc);
        let evaporate_roll = self.draw_enchant(evaporates);
        let outcome = nethacked_core::enchant_weapon(spe, sobj.buc, evaporate_roll, gain_roll);
        self.chwepon(sobj, uwep, outcome, events);
    }

    /// C `oclass == WEAPON_CLASS || is_weptool(obj)`.
    fn is_weapon(&self, id: ItemId) -> bool {
        self.oclass(id).is_some_and(|class| {
            let skill = self.otyp(id).and_then(item_skill_id);
            class == ItemClass::Weapon || is_weptool(class, skill)
        })
    }

    /// `chwepon` without a weapon in hand: only a cursed tin opener gains.
    // C: wield.c chwepon
    fn chwepon_no_weapon(&mut self, otmp: &ItemRecord, events: &mut Vec<GameEvent>) {
        let itch = otmp.buc == Buc::Cursed; // C amount < 0
        let welds = self.uwep().filter(|id| !itch && self.will_weld(*id));
        let buf = match welds {
            Some(opener) => {
                let seen = !self.blind();
                let who = self.yobjnam2_observe(opener, None);
                let plural = self.is_plural(opener);
                if seen {
                    self.set_bknown(opener, !self.hallucination());
                }
                self.uncurse(opener);
                if seen {
                    Messages::glows_with_amber_aura(&who, plural, self.locale)
                } else {
                    Messages::your_right_hand_tingles(self.locale).into()
                }
            }
            None => Messages::your_hands_twitch(itch, self.locale).into(),
        };
        self.strange_feeling(otmp, &buf, events);
        self.exercise(Attr::Dex, !itch, events);
    }

    /// `chwepon` of the wielded weapon: the scroll `otmp` changes it to
    /// `outcome`. A hero who sees a weapon of known enchantment glow knows
    /// the scroll; one that lowers it must be known to be cursed.
    // C: wield.c chwepon
    fn chwepon(
        &mut self,
        otmp: &ItemRecord,
        uwep: ItemId,
        outcome: EnchantOutcome,
        events: &mut Vec<GameEvent>,
    ) {
        // not modelled: a worm tooth or a crysknife (`simpleonames`), a stack fused with its
        // `encumber_msg`; an artifact that resists the change of its name (M7)
        let (blind, loc) = (self.blind(), self.locale);
        let raised = otmp.buc != Buc::Cursed; // C amount >= 0
        let who = self.yobjnam2_observe(uwep, None);
        let plural = self.is_plural(uwep);
        let EnchantOutcome::Changed(spe) = outcome else {
            let line = Messages::weapon_evaporates(&who, plural, raised, blind, loc);
            say(events, &line);
            self.useupall(uwep); // let all of them disappear
            return;
        };
        let item = &self.arena.items[uwep];
        let amount = i32::from(spe) - i32::from(item.enchantment);
        let known = item.obj.known;
        if !blind {
            let line = Messages::weapon_glows(&who, plural, raised, amount, loc);
            say(events, &line);
            if known && (amount > 0 || (amount < 0 && otmp.obj.bknown)) {
                self.makeknown(K::SCR_ENCHANT_WEAPON);
            }
        }
        if amount < 0 {
            self.costly_alteration(uwep, crate::shk::COST_DECHNT, events);
        }
        self.arena.items[uwep].enchantment = spe;
        if amount > 0 {
            self.buc_of_lit(uwep, Self::uncurse, events);
            if self.arena.items[uwep].obj.unpaid {
                self.alter_cost(uwep, 0);
            }
        }
        // not modelled: Magicbane's clue and the warning vibration of a
        // weapon above +5, with its rn2(7) (M7)
    }

    /// `seffect_enchant_armor`'s glow and what it does to the armor `otmp`.
    // C: read.c seffect_enchant_armor
    pub(crate) fn armor_enchanted(
        &mut self,
        sobj: &ItemRecord,
        otmp: ItemId,
        outcome: EnchantOutcome,
        events: &mut Vec<GameEvent>,
    ) {
        // not modelled: a confused reading, which proofs the armor, dragon
        // scales that merge and harden, their light after by
        // `maybe_adjust_light`, and the warning vibration (M7b)
        let glow = self.armor_glow(otmp, sobj.buc == Buc::Cursed);
        let who = self.yname2_observe(otmp);
        let (plural, loc) = (self.is_plural(otmp), self.locale);
        match outcome {
            EnchantOutcome::Evaporated => {
                self.arena.items[otmp].obj.in_use = true;
                say(events, &Messages::armor_evaporates(&who, plural, glow, loc));
                self.remove_worn_item(otmp, false, events); // its _off undoes the bonus
                self.useup(otmp);
            }
            EnchantOutcome::Changed(spe) => {
                let gain = i32::from(spe) - self.spe(otmp);
                say(
                    events,
                    &Messages::armor_glows(&who, plural, glow, gain, loc),
                );
                if gain < 0 {
                    // the bill keeps what it was
                    self.costly_alteration(otmp, crate::shk::COST_DECHNT, events);
                }
                self.arena.items[otmp].enchantment = spe;
                self.adj_abon(otmp, gain);
                if gain > 0 && self.arena.items[otmp].obj.unpaid {
                    self.alter_cost(otmp, 0);
                }
            }
        }
    }

    /// C's `same_color` and the color of the glow.
    // C: read.c seffect_enchant_armor
    fn armor_glow(&self, otmp: ItemId, scursed: bool) -> ArmorGlow {
        if self.blind() {
            return ArmorGlow::Blind;
        }
        match (scursed, self.otyp(otmp)) {
            (true, Some(K::BLACK_DRAGON_SCALE_MAIL | K::BLACK_DRAGON_SCALES))
            | (
                false,
                Some(
                    K::SILVER_DRAGON_SCALE_MAIL | K::SILVER_DRAGON_SCALES | K::SHIELD_OF_REFLECTION,
                ),
            ) => ArmorGlow::SameColor,
            (true, _) => ArmorGlow::Black,
            (false, _) => ArmorGlow::Silver,
        }
    }

    /// `seffect_enchant_armor` of a hero without armor.
    // C: read.c seffect_enchant_armor
    pub(crate) fn no_armor_to_enchant(&mut self, sobj: &ItemRecord, events: &mut Vec<GameEvent>) {
        let txt = Messages::your_skin_glows(self.blind(), self.locale);
        self.strange_feeling(sobj, txt, events);
        let good = sobj.buc != Buc::Cursed;
        self.exercise(Attr::Con, good, events);
        self.exercise(Attr::Str, good, events);
    }

    /// The line of `p_glow1`, `p_glow2` or `p_glow3`, by `glow`. It tells
    /// neither the type nor the charges of `obj`.
    // C: read.c p_glow1, p_glow2, p_glow3
    pub(crate) fn recharge_glows(
        &mut self,
        obj: ItemId,
        glow: RechargeGlow,
        events: &mut Vec<GameEvent>,
    ) {
        let who = self.yobjnam2_observe(obj, None);
        let plural = self.is_plural(obj);
        let line = Messages::recharge_glows(&who, plural, glow, self.blind(), self.locale);
        say(events, &line);
    }

    /// "Your wand vibrates briefly.", as `stripspe` and a crystal ball say it.
    // C: read.c stripspe, recharge
    pub(crate) fn vibrates_briefly(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let who = self.yobjnam2_observe(obj, None);
        let line = Messages::vibrates_briefly(&who, self.is_plural(obj), self.locale);
        say(events, &line);
    }

    /// `wand_explode`'s line for a wand charged too often.
    // C: read.c wand_explode
    pub(crate) fn overcharged_explodes(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let who = self.yname2_observe(obj);
        say(
            events,
            &Messages::overcharged_wand_explodes(&who, self.locale),
        );
    }
}

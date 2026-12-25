//! The scrolls of enchant armor and destroy armor.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{ItemKindId as K, RoleId, WornMask};
use nethacked_i18n::grammar::an;
use nethacked_i18n::{ArmorGlow, Coating, GlowColor, Messages, RechargeGlow};
use nethacked_types::{Buc, ItemClass};

use super::Reading;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::question::{ItemsAsk, QuestionRow, DESTROY_ARMOR};
use crate::shk::{COST_DECHNT, COST_DEGRD};
use crate::untrap::GetobjOk;
use crate::wish::SPE_LIM;
use crate::world::{say, SimulationWorld};

/// C `is_elven_armor(otmp)`.
// C: obj.h is_elven_armor
pub(crate) fn is_elven_armor(otyp: Option<K>) -> bool {
    matches!(
        otyp,
        Some(
            K::ELVEN_LEATHER_HELM
                | K::ELVEN_MITHRIL_COAT
                | K::ELVEN_CLOAK
                | K::ELVEN_SHIELD
                | K::ELVEN_BOOTS
        )
    )
}

impl SimulationWorld {
    /// C `cap_spe(obj)`: `spe` stays within 99 of zero.
    // C: read.c cap_spe
    pub(crate) fn cap_spe(&mut self, obj: ItemId) {
        let spe = &mut self.arena.items[obj].enchantment;
        let lim = SPE_LIM as i8;
        *spe = (*spe).clamp(-lim, lim);
    }

    // C: read.c seffect_enchant_armor
    pub(crate) fn seffect_enchant_armor(
        &mut self,
        id: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Reading {
        let buc = self.arena.items[id].buc;
        let scursed = buc == Buc::Cursed;
        let Some(otmp) = self.some_armor(self.player_id) else {
            let txt = Messages::your_skin_glows(self.blind(), self.locale);
            let gone = self.strange_reading(id, txt, events);
            self.exercise(Attr::Con, !scursed, events);
            self.exercise(Attr::Str, !scursed, events);
            return gone;
        };
        if self.confusion() {
            let coat = match (scursed, self.armcat(otmp) == Some(ArmorSlot::Shield)) {
                (true, _) => Coating::BlackGlow,
                (false, true) => Coating::Layer,
                (false, false) => Coating::Shield,
            };
            self.proofed_by_scroll(otmp, coat, events);
            return false.into();
        }
        // elven armor vibrates warningly when enchanted beyond a limit
        let otyp = self.otyp(otmp);
        let special =
            is_elven_armor(otyp) || (self.role_is(RoleId::Wizard) && otyp == Some(K::CORNUTHAUM));
        let lim = if special { 5 } else { 3 };
        let s = if scursed {
            -self.spe(otmp)
        } else {
            self.spe(otmp)
        };
        if s > lim && self.rn2(s as u32) != 0 {
            self.armor_evaporates(otmp, scursed, events);
            return false.into();
        }
        let gain = self.armor_gain(otmp, s, special, buc);
        let scales = self.is_dragon_scales(otmp);
        if gain >= 0 && scales {
            self.scales_harden(otmp, buc, events);
            return false.into();
        }
        let known = self.armor_gains(otmp, gain, buc, events);
        if self.spe(otmp) > lim && (special || self.rn2(7) == 0) {
            self.vibrates_warningly(otmp, self.blind(), events);
        }
        known.into()
    }

    /// C `Is_dragon_scales(obj)`.
    // C: obj.h Is_dragon_scales
    fn is_dragon_scales(&self, obj: ItemId) -> bool {
        let scales = K::GRAY_DRAGON_SCALES..=K::YELLOW_DRAGON_SCALES;
        self.otyp(obj).is_some_and(|k| scales.contains(&k))
    }

    /// "Your shield suddenly vibrates unexpectedly."
    // C: part of read.c seffect_enchant_armor, wield.c chwepon
    pub(super) fn vibrates_warningly(
        &mut self,
        obj: ItemId,
        again: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let who = self.yobjnam2_observe(obj, None);
        let line = Messages::suddenly_vibrates(&who, self.is_plural(obj), again, self.locale);
        say(events, &line);
    }

    /// A confused reading: the armor or the weapon `obj` is proof against
    /// erosion and repaired, or with a cursed scroll no longer proof.
    // C: part of read.c seffect_enchant_armor, seffect_enchant_weapon
    pub(super) fn proofed_by_scroll(
        &mut self,
        obj: ItemId,
        coat: Coating,
        events: &mut Vec<GameEvent>,
    ) {
        let proof = matches!(coat, Coating::Shield | Coating::Layer);
        let (blind, loc) = (self.blind(), self.locale);
        let item = &mut self.arena.items[obj];
        let was_proof = item.proofed;
        item.proofed = false; // for messages
        item.obj.rknown = !blind;
        let weapon = item.class != ItemClass::Armor;
        let who = self.yobjnam2_observe(obj, None);
        let plural = self.is_plural(obj);
        match (blind, weapon) {
            (true, true) => say(events, Messages::your_weapon_feels_warm(loc)),
            (true, false) => say(events, &Messages::feels_warm(&who, plural, loc)),
            (false, _) => say(events, &Messages::covered_by(&who, plural, coat, loc)),
        }
        let item = &mut self.arena.items[obj];
        if proof && (item.erosion != 0 || item.obj.oeroded2 != 0) {
            (item.erosion, item.obj.oeroded2) = (0, 0);
            let who = self.yobjnam2_observe(obj, None);
            say(events, &Messages::as_good_as_new(&who, plural, blind, loc));
        }
        self.set_proof(obj, was_proof, proof, events);
    }

    /// The shop charges for the lost proof before it is gone.
    // C: part of read.c seffect_enchant_armor, seffect_destroy_armor
    fn set_proof(&mut self, obj: ItemId, was: bool, now: bool, events: &mut Vec<GameEvent>) {
        if was && !now {
            self.arena.items[obj].proofed = true;
            self.costly_alteration(obj, COST_DEGRD, events);
        }
        self.arena.items[obj].proofed = now;
    }

    // C: part of read.c seffect_enchant_armor
    fn armor_evaporates(&mut self, otmp: ItemId, scursed: bool, events: &mut Vec<GameEvent>) {
        let glow = self.armor_glow(otmp, scursed);
        self.arena.items[otmp].obj.in_use = true;
        let who = self.yname2_observe(otmp);
        let line = Messages::armor_evaporates(&who, self.is_plural(otmp), glow, self.locale);
        say(events, &line);
        self.remove_worn_item(otmp, false, events); // its _off undoes the bonus
        self.useup(otmp);
    }

    /// The power of the enchantment, less than zero of a cursed scroll. `s` is
    /// what the armor has, with the scroll's sign.
    // C: part of read.c seffect_enchant_armor
    fn armor_gain(&mut self, otmp: ItemId, s: i32, special: bool, buc: Buc) -> i32 {
        // 2 for -1 to +0 armor; 1 for +1 to +2 armor; 0 for +3 to +4 armor
        let mut s = (4 - s.max(-100)) / 2;
        // Elven/artifact and nonmagical armor is easier to enchant
        let magic = self.otyp(otmp).is_some_and(|k| self.oc_magic(k));
        s += i32::from(special) + i32::from(!magic) + i32::from(buc == Buc::Blessed);
        s = if s <= 0 {
            let spe = self.spe(otmp);
            i32::from(spe > 0 && self.rn2(spe as u32) == 0)
        } else {
            self.rnd(s as u32) as i32
        };
        s = s.min(11);
        match buc {
            Buc::Cursed => -s,
            _ => s,
        }
    }

    /// Dragon scales become dragon scale mail.
    // C: part of read.c seffect_enchant_armor
    fn scales_harden(&mut self, otmp: ItemId, sbuc: Buc, events: &mut Vec<GameEvent>) {
        let was_lit = self.arena.items[otmp].obj.lamplit;
        let old_light = self.arti_light_radius(otmp);
        let who = self.yname2_observe(otmp);
        say(events, &Messages::merges_and_hardens(&who, self.locale));
        self.setworn(None, WornMask::W_ARM);
        if let Some(K(scales)) = self.otyp(otmp) {
            // assumes same order
            let mail = scales + K::GRAY_DRAGON_SCALE_MAIL.0 - K::GRAY_DRAGON_SCALES.0;
            self.set_otyp(otmp, K(mail));
        }
        // bless() and uncurse() must not adjust the light
        self.arena.items[otmp].obj.lamplit = false;
        let buc = self.arena.items[otmp].buc;
        if sbuc == Buc::Blessed {
            self.arena.items[otmp].enchantment += 1;
            self.cap_spe(otmp);
            if buc != Buc::Blessed {
                self.bless(otmp);
            }
        } else if buc == Buc::Cursed {
            self.uncurse(otmp);
        }
        self.arena.items[otmp].obj.known = true;
        self.setworn(Some(otmp), WornMask::W_ARM);
        if self.arena.items[otmp].obj.unpaid {
            self.alter_cost(otmp, 0); // shop bill
        }
        self.arena.items[otmp].obj.lamplit = was_lit;
        if old_light != 0 {
            self.maybe_adjust_light(otmp, old_light, events);
        }
    }

    /// The armor glows, takes the scroll's blessing or curse, and gains `s`.
    /// C's `gk.known`.
    // C: part of read.c seffect_enchant_armor
    fn armor_gains(
        &mut self,
        otmp: ItemId,
        s: i32,
        sbuc: Buc,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let glow = self.armor_glow(otmp, sbuc == Buc::Cursed);
        let who = self.yname2_observe(otmp);
        let plural = self.is_plural(otmp);
        say(
            events,
            &Messages::armor_glows(&who, plural, glow, s, self.locale),
        );
        if s < 0 {
            self.costly_alteration(otmp, COST_DECHNT, events);
        }
        match (sbuc, self.arena.items[otmp].buc) {
            (Buc::Cursed, Buc::Uncursed | Buc::Blessed) => {
                self.buc_of_lit(otmp, Self::curse, events);
            }
            (Buc::Blessed, Buc::Uncursed | Buc::Cursed) => {
                self.buc_of_lit(otmp, Self::bless, events);
            }
            (Buc::Uncursed, Buc::Cursed) => self.buc_of_lit(otmp, Self::uncurse, events),
            _ => {}
        }
        if s == 0 {
            return false;
        }
        let oldspe = self.spe(otmp);
        let spe = &mut self.arena.items[otmp].enchantment;
        *spe = spe.saturating_add(s as i8);
        self.cap_spe(otmp); // might throttle the gain
        let s = self.spe(otmp) - oldspe;
        if s != 0 {
            self.adj_abon(otmp, s); // armor bonus for Dex or Int+Wis
        }
        if s > 0 && self.arena.items[otmp].obj.unpaid {
            self.alter_cost(otmp, 0);
        }
        self.arena.items[otmp].obj.known
    }

    /// C's `same_color` and the color of the glow.
    // C: part of read.c seffect_enchant_armor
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

    // C: read.c seffect_destroy_armor
    pub(crate) fn seffect_destroy_armor(
        &mut self,
        id: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Reading {
        let otmp = self.some_armor(self.player_id);
        let sobj = self.arena.items[id].clone();
        if self.confusion() {
            let Some(otmp) = otmp else {
                return self.armor_itches(id, true, events);
            };
            let was = self.arena.items[otmp].proofed;
            self.arena.items[otmp].proofed = false; // for messages
            self.recharge_glows(otmp, RechargeGlow::For(GlowColor::Purple), events);
            self.set_proof(otmp, was, sobj.buc == Buc::Cursed, events);
            return false.into();
        }
        if sobj.buc == Buc::Cursed {
            return match otmp.filter(|o| self.arena.items[*o].buc == Buc::Cursed) {
                Some(otmp) => {
                    self.cursed_armor_vibrates(otmp, events);
                    false.into()
                }
                None => self.disintegrate_arm(otmp, events).into(),
            };
        }
        let blessed = sobj.buc == Buc::Blessed;
        if let Some(otmp) = otmp.filter(|_| blessed && self.count_worn_armor() > 1) {
            self.ask_armor_to_destroy(&sobj, id, otmp, events);
            return Reading::Asked;
        }
        if (blessed && self.disintegrate_cursed_armor(events)) || self.destroy_arm(events) {
            return true.into();
        }
        self.armor_itches(id, false, events)
    }

    /// C's `strange_feeling` of one without armor.
    // C: part of read.c seffect_destroy_armor
    fn armor_itches(&mut self, id: ItemId, bones: bool, events: &mut Vec<GameEvent>) -> Reading {
        let txt = Messages::your_skin_itches(bones, self.locale);
        let gone = self.strange_reading(id, txt, events);
        self.exercise(Attr::Str, false, events);
        self.exercise(Attr::Con, false, events);
        gone
    }

    /// Armor and scroll both cursed.
    // C: part of read.c seffect_destroy_armor
    fn cursed_armor_vibrates(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let who = self.yobjnam2_observe(otmp, None);
        let line = Messages::vibrates(&who, self.is_plural(otmp), self.locale);
        say(events, &line);
        if self.spe(otmp) >= -6 {
            self.arena.items[otmp].enchantment -= 1;
            self.adj_abon(otmp, -1);
        }
        let long = self.hero.afflictions.transient.stunned + self.rn1(10, 10) as u32;
        self.make_stunned(long, true, events);
    }

    /// The blessed scroll lets her choose. The question's one row is the armor
    /// that chance picked, which goes if she names none.
    // C: part of read.c seffect_destroy_armor
    fn ask_armor_to_destroy(
        &mut self,
        sobj: &ItemRecord,
        id: ItemId,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.oc_name_known(K::SCR_DESTROY_ARMOR) {
            let what = an(&self.actualoname(id));
            say(events, &Messages::this_is(&what, self.locale));
        }
        debug_assert_eq!(sobj.buc, Buc::Blessed);
        let row = QuestionRow {
            item: otmp,
            letter: self.inv_letter(otmp),
            text: String::new(),
        };
        let prompt = self.getobj_question(&DESTROY_ARMOR);
        self.ask_items(ItemsAsk::DestroyArmor { scroll: id }, prompt, vec![row]);
    }

    /// The blessed scroll's chosen armor, or `picked`, chance's, when she named
    /// none; then the end of `doread`.
    // C: part of read.c seffect_destroy_armor
    pub(crate) fn destroy_chosen_armor(
        &mut self,
        scroll: ItemId,
        chosen: Option<ItemId>,
        picked: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        let worn = |o: &ItemId| self.any_worn_armor_ok(*o) == GetobjOk::Suggest;
        let otmp = chosen.filter(worn).or(picked);
        self.disintegrate_arm(otmp, events);
        self.reading_ends(scroll, true);
    }

    /// C `disintegrate_cursed_armor()`: a random cursed armor that she wears
    /// turns to dust.
    // C: read.c disintegrate_cursed_armor
    fn disintegrate_cursed_armor(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let slots = [
            ArmorSlot::Suit,
            ArmorSlot::Cloak,
            ArmorSlot::Helmet,
            ArmorSlot::Shield,
            ArmorSlot::Gloves,
            ArmorSlot::Boots,
            ArmorSlot::Shirt,
        ];
        let cursed = |o: &ItemId| self.arena.items[*o].buc == Buc::Cursed;
        let worn = slots.into_iter().filter_map(|s| self.worn_in(s));
        let armors: Vec<ItemId> = worn.filter(cursed).collect();
        if armors.is_empty() {
            return false;
        }
        let one = armors[self.rn2(armors.len() as u32) as usize];
        self.disintegrate_arm(Some(one), events)
    }
}

//! The scroll of enchant weapon and C `wield.c` `chwepon`.

use nethacked_arena::ItemId;
use nethacked_data::{item_skill_id, ItemKindId as K};
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::{Coating, Messages};
use nethacked_types::{Buc, ItemClass};

use super::Reading;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::shk::{COST_DECHNT, COST_DEGRD};
use crate::trap::parts::Part;
use crate::weapon::is_weptool;
use crate::world::{say, SimulationWorld};

/// C `is_elven_weapon(otmp)`.
// C: obj.h is_elven_weapon
fn is_elven_weapon(otyp: Option<K>) -> bool {
    matches!(
        otyp,
        Some(
            K::ELVEN_ARROW
                | K::ELVEN_SPEAR
                | K::ELVEN_DAGGER
                | K::ELVEN_SHORT_SWORD
                | K::ELVEN_BROADSWORD
                | K::ELVEN_BOW
        )
    )
}

impl SimulationWorld {
    // C: read.c seffect_enchant_weapon
    pub(crate) fn seffect_enchant_weapon(
        &mut self,
        id: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Reading {
        let buc = self.arena.items[id].buc;
        let uwep = self.uwep();
        let erodes = |w: &Self, o: &ItemId| {
            let class = w.arena.items[*o].class;
            class != ItemClass::Armor && w.erosion_matters(class, w.otyp(*o))
        };
        if let Some(uwep) = uwep.filter(|o| self.confusion() && erodes(self, o)) {
            let coat = match buc {
                Buc::Cursed => Coating::PurpleGlow,
                _ => Coating::Shield,
            };
            self.proofed_by_scroll(uwep, coat, events);
            return false.into();
        }
        let s = match (buc, uwep.map(|o| self.spe(o))) {
            (Buc::Cursed, _) => -1,
            (_, None) => 1,
            // usually 0, maybe 1
            (_, Some(spe @ 9..)) => i32::from(self.rn2(spe as u32) == 0),
            (Buc::Blessed, Some(spe)) => self.rnd((3 - spe / 3) as u32) as i32,
            (Buc::Uncursed, Some(_)) => 1,
        };
        let reading = self.chwepon(id, s, events);
        if let Some(uwep) = self.uwep() {
            self.cap_spe(uwep);
        }
        reading
    }

    /// C `oclass == WEAPON_CLASS || is_weptool(obj)`.
    fn is_weapon(&self, id: ItemId) -> bool {
        self.oclass(id).is_some_and(|class| {
            let skill = self.otyp(id).and_then(item_skill_id);
            class == ItemClass::Weapon || is_weptool(class, skill)
        })
    }

    /// `chwepon` without a weapon in hand: only a cursed tin opener gains.
    // C: part of wield.c chwepon
    fn chwepon_no_weapon(
        &mut self,
        otmp: ItemId,
        itch: bool,
        events: &mut Vec<GameEvent>,
    ) -> Reading {
        let welds = self.uwep().filter(|id| !itch && self.will_weld(*id));
        let hand = self.body_part(self.player_id, Part::Hand);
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
                    Messages::your_right_hand_tingles(hand, self.locale)
                }
            }
            None => Messages::your_hands_twitch(&makeplural(hand), itch, self.locale),
        };
        let gone = self.strange_reading(otmp, &buf, events);
        self.exercise(Attr::Dex, !itch, events);
        gone
    }

    /// C `chwepon(otmp, amount)`: the scroll `otmp` changes the enchantment of
    /// the wielded weapon. A hero who sees a weapon of known enchantment glow
    /// knows the scroll; one that lowers it must be known to be cursed.
    // C: wield.c chwepon
    fn chwepon(&mut self, otmp: ItemId, amount: i32, events: &mut Vec<GameEvent>) -> Reading {
        let Some(uwep) = self.uwep().filter(|id| self.is_weapon(*id)) else {
            return self.chwepon_no_weapon(otmp, amount < 0, events);
        };
        let bknown = self.bknown(otmp);
        match self.otyp(uwep) {
            Some(K::WORM_TOOTH) if amount >= 0 => {
                self.tooth_turns(uwep, true, true, events);
                return false.into();
            }
            Some(K::CRYSKNIFE) if amount < 0 => {
                self.tooth_turns(uwep, false, bknown, events);
                return false.into();
            }
            _ => {}
        }
        let (blind, loc) = (self.blind(), self.locale);
        let who = self.yobjnam2_observe(uwep, None);
        let plural = self.is_plural(uwep);
        if amount < 0 && self.artifact_keeps_its_name(uwep) {
            if !blind {
                say(events, &Messages::faintly_glows_black(&who, plural, loc));
            }
            return false.into();
        }
        // there is a (soft) upper and lower limit to uwep->spe
        let spe = self.spe(uwep);
        if ((spe > 5 && amount >= 0) || (spe < -5 && amount < 0)) && self.rn2(3) != 0 {
            let line = Messages::weapon_evaporates(&who, plural, amount >= 0, blind, loc);
            say(events, &line);
            self.useupall(uwep); // let all of them disappear
            return false.into();
        }
        if !blind {
            let line = Messages::weapon_glows(&who, plural, amount >= 0, amount, loc);
            say(events, &line);
            let known = self.arena.items[uwep].obj.known;
            if known && (amount > 0 || (amount < 0 && bknown)) {
                self.makeknown(K::SCR_ENCHANT_WEAPON);
            }
        }
        self.weapon_gains(uwep, amount, events);
        false.into()
    }

    /// The weapon takes `amount`, and tells when that is too much.
    // C: part of wield.c chwepon
    fn weapon_gains(&mut self, uwep: ItemId, amount: i32, events: &mut Vec<GameEvent>) {
        if amount < 0 {
            self.costly_alteration(uwep, COST_DECHNT, events);
        }
        let spe = &mut self.arena.items[uwep].enchantment;
        *spe = spe.saturating_add(amount as i8);
        if amount > 0 {
            if self.arena.items[uwep].buc == Buc::Cursed {
                self.buc_of_lit(uwep, Self::uncurse, events);
            }
            if self.arena.items[uwep].obj.unpaid {
                self.alter_cost(uwep, 0);
            }
        }
        let spe = self.spe(uwep);
        // an obscure clue to the spe dependent reaction of Magicbane
        if self.u_wield_art("ART_MAGICBANE") && spe >= 0 {
            let hand = self.body_part(self.player_id, Part::Hand);
            let flinches = amount > 1 && spe > 1;
            say(
                events,
                &Messages::right_hand_flinches(hand, flinches, self.locale),
            );
        }
        // elven weapons vibrate warningly when enchanted beyond a limit
        let warns =
            |w: &Self| is_elven_weapon(w.otyp(uwep)) || w.arena.items[uwep].artifact_id.is_some();
        if spe > 5 && (warns(self) || self.rn2(7) == 0) {
            self.vibrates_warningly(uwep, false, events);
        }
    }

    /// C `restrict_name(uwep, ONAME(uwep))` of an artifact: true but for the
    /// two of `artilist[]` that have neither `SPFX_NOGEN` nor `SPFX_RESTR`.
    // C: part of artifact.c restrict_name
    fn artifact_keeps_its_name(&self, uwep: ItemId) -> bool {
        let artifact = self.arena.items[uwep].artifact_id.as_deref();
        artifact.is_some_and(|a| !matches!(a, "ART_ORCRIST" | "ART_STING"))
    }

    /// A worm tooth becomes a crysknife (`sharper`), or a crysknife a worm
    /// tooth; a stack fuses into one.
    // C: part of wield.c chwepon
    fn tooth_turns(
        &mut self,
        uwep: ItemId,
        sharper: bool,
        shows: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let multiple = self.arena.items[uwep].quantity > 1;
        let name = self.simpleonames(uwep);
        let line = Messages::sharper_or_duller(&name, multiple, sharper, self.locale);
        say(events, &line);
        if !sharper {
            self.costly_alteration(uwep, COST_DEGRD, events);
        }
        self.set_otyp(uwep, if sharper { K::CRYSKNIFE } else { K::WORM_TOOTH });
        self.arena.items[uwep].proofed = false;
        if multiple {
            self.arena.items[uwep].quantity = 1;
            self.set_own_weight(uwep);
        }
        if sharper {
            if self.arena.items[uwep].buc == Buc::Cursed {
                self.uncurse(uwep);
            }
            // update shop bill to reflect new higher value
            if self.arena.items[uwep].obj.unpaid {
                self.alter_cost(uwep, 0);
            }
        }
        if shows {
            self.makeknown(K::SCR_ENCHANT_WEAPON);
        }
        if multiple {
            self.encumber_msg(events);
        }
    }
}

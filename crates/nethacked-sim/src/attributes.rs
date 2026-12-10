//! Hero attributes, ported from C `attrib.c` (`acurr`, `acurrstr`,
//! `adjattrib`, `gainstr`, `losestr`, `restore_attrib`), `botl.c`
//! (`get_strength_str`) and the potions that change them (`potion.c`
//! `peffect_gain_ability`, `peffect_restore_ability`). Exercise is in
//! `exercise.rs`.

use nethacked_arena::ItemRecord;
use nethacked_core::ac::ArmorSlot;
use nethacked_core::nutrition::{hunger_of_nutrition, HungerState};
use nethacked_data::roles::race_stats;
use nethacked_data::ItemKindId;
use nethacked_i18n::Messages;
use nethacked_types::Buc;
use serde::{Deserialize, Serialize};

use crate::actions::equipment::resolve_item_def;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `A_STR`..`A_CHA`, in C's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Attr {
    Str,
    Int,
    Wis,
    Dex,
    Con,
    Cha,
}

impl Attr {
    /// `A_STR`..`A_CHA`; `Attr::ALL[i]` is the attribute of C index `i`.
    pub const ALL: [Self; 6] = [
        Self::Str,
        Self::Int,
        Self::Wis,
        Self::Dex,
        Self::Con,
        Self::Cha,
    ];

    /// The C index (`A_STR` is 0).
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// C `STR18(100)`: 18/**.
const STR18_100: i32 = 118;
/// C `STR19(25)`: the encoded strength cap.
const STR19_25: i32 = 125;

/// C `botl.c get_strength_str` for Str, the plain number for the others:
/// "18/50", "18/**", "25".
pub fn attr_text(a: Attr, value: i32) -> String {
    match (a, value) {
        (Attr::Str, v) if v > STR18_100 => (v - 100).to_string(),
        (Attr::Str, STR18_100) => "18/**".into(),
        (Attr::Str, v) if v > 18 => format!("18/{:02}", v - 18),
        _ => value.to_string(),
    }
}

/// Serde skip predicate for the attribute arrays of `HeroProgress`.
pub(crate) fn all_zero(a: &[i32; 6]) -> bool {
    *a == [0; 6]
}

/// C `svc.context.next_attrib_check` at the start (allmain.c).
pub(crate) fn first_attrib_check() -> u64 {
    600
}

impl SimulationWorld {
    /// C `acurr`: base plus temporary and worn bonuses, within 3..25 (Str
    /// 3..125, and 125 in gauntlets of power); Int and Wis are 6 under a
    /// dunce cap, Con 25 while wielding Ogresmasher. A nymph form's Cha 18
    /// waits for polymorph forms.
    // C: attrib.c acurr
    pub fn acurr(&self, a: Attr) -> i32 {
        let i = a.index();
        let p = &self.progress;
        let tmp = p.abon[i] + p.atemp[i] + p.attr_base[i];
        let special = match a {
            Attr::Str => Some(if tmp >= STR19_25 || self.gauntlets_of_power() {
                STR19_25
            } else {
                tmp.max(3)
            }),
            Attr::Con if self.wields_artifact("ART_OGRESMASHER") => Some(25),
            Attr::Int | Attr::Wis if self.wears_dunce_cap() => Some(6),
            _ => None,
        };
        special.unwrap_or(tmp.clamp(3, 25))
    }

    /// C `acurrstr`: Str folded to 3..25 for formulas.
    // C: attrib.c acurrstr
    pub fn acurrstr(&self) -> i32 {
        nethacked_core::inventory::capacity_strength(self.acurr(Attr::Str))
    }

    /// `ACURR(i)` by C index `i` ([`crate::progress::A_STR`]..).
    ///
    /// # Panics
    ///
    /// Panics if `i >= 6`.
    pub fn hero_attr(&self, i: usize) -> i32 {
        self.acurr(Attr::ALL[i])
    }

    fn worn_kind(&self, slot: ArmorSlot, kind: ItemKindId) -> bool {
        let item = self
            .equipment
            .worn(slot)
            .and_then(|id| self.arena.items.get(id));
        let def = item.and_then(|item| resolve_item_def(item, &self.ruleset));
        def.is_some_and(|def| def.id == Some(kind))
    }

    fn gauntlets_of_power(&self) -> bool {
        self.worn_kind(ArmorSlot::Gloves, ItemKindId::GAUNTLETS_OF_POWER)
    }

    fn wears_dunce_cap(&self) -> bool {
        self.worn_kind(ArmorSlot::Helmet, ItemKindId::DUNCE_CAP)
    }

    fn wields_artifact(&self, artifact: &str) -> bool {
        let item = self.wielded_item.and_then(|id| self.arena.items.get(id));
        item.is_some_and(|item| item.artifact_id.as_deref() == Some(artifact))
    }

    /// C `adjattrib(ndx, incr, msgflg)`: change attribute `a` by `incr`. A
    /// gain raises the maximum up to the race's; a loss below the race
    /// minimum lowers the maximum instead. `msgflg` > 0 is silent, 0 always
    /// tells, < 0 tells only a change. Returns whether the current value
    /// changed, and the messages. Sustain ability is not modelled yet.
    // C: attrib.c adjattrib
    pub fn adjattrib(&mut self, a: Attr, incr: i32, msgflg: i32) -> (bool, Vec<GameEvent>) {
        let mut events = Vec::new();
        let changed = self.adjattrib_into(a, incr, msgflg, &mut events);
        (changed, events)
    }

    /// [`Self::adjattrib`] into the caller's events.
    // C: attrib.c adjattrib
    pub(crate) fn adjattrib_into(
        &mut self,
        a: Attr,
        incr: i32,
        msgflg: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if incr == 0 || self.progress.attr_base == [0; 6] {
            return false;
        }
        if matches!(a, Attr::Int | Attr::Wis) && self.wears_dunce_cap() {
            if msgflg == 0 {
                say(events, Messages::cap_constricts(self.locale));
            }
            return false;
        }
        let i = a.index();
        let old = (
            self.acurr(a),
            self.progress.attr_base[i],
            self.progress.attr_max[i],
        );
        self.shift_base(i, incr);
        let (gain, abon) = (incr > 0, self.progress.abon[i]);
        if self.acurr(a) == old.0 {
            if msgflg == 0 {
                let p = &self.progress;
                let text = if (p.attr_base[i], p.attr_max[i]) == (old.1, old.2) {
                    let currently = if gain { abon < 0 } else { abon > 0 };
                    Messages::attr_at_limit(i, gain, currently, self.locale)
                } else {
                    Messages::attr_innate(i, gain, self.locale)
                };
                say(events, &text);
            }
            return false;
        }
        self.progress.attr_exercise[i] = 0;
        if msgflg <= 0 {
            let text = Messages::attr_feel(i, gain, !(-1..=1).contains(&incr), self.locale);
            say(events, &text);
        }
        if matches!(a, Attr::Str | Attr::Con) {
            self.encumber_msg(events);
        }
        true
    }

    /// The `ABASE`/`AMAX` arithmetic of `adjattrib`. `ATTRMAX(A_STR)` of a
    /// polymorph form (`uasmon_maxStr`) waits for polymorph forms.
    // C: attrib.c adjattrib
    fn shift_base(&mut self, i: usize, incr: i32) {
        let race = race_stats(self.hero_race);
        let (min, max) = (race.attr_min[i], race.attr_max[i]);
        let p = &mut self.progress;
        p.attr_base[i] += incr;
        if incr > 0 {
            if p.attr_base[i] > p.attr_max[i] {
                p.attr_max[i] = p.attr_base[i].min(max);
                p.attr_base[i] = p.attr_max[i];
            }
        } else if p.attr_base[i] < min {
            let decr = self.rn2((min - self.progress.attr_base[i] + 1) as u32) as i32;
            let p = &mut self.progress;
            p.attr_base[i] = min;
            p.attr_max[i] = (p.attr_max[i] - decr).max(min);
        }
    }

    /// C `gainstr(otmp, incr, givemsg)`: `incr` 0 rolls the gain from the
    /// base Str (1 or 1..6 below 18, 1..10 below 18/85, else 1); a cursed
    /// source takes it away instead.
    // C: attrib.c gainstr
    pub fn gainstr(&mut self, cursed: bool, incr: i32, givemsg: bool) -> Vec<GameEvent> {
        let mut num = incr;
        if num == 0 {
            let base = self.progress.attr_base[Attr::Str.index()];
            num = if base < 18 {
                if self.rn2(4) != 0 {
                    1
                } else {
                    self.rnd(6) as i32
                }
            } else if base < 18 + 85 {
                self.rnd(10) as i32
            } else {
                1
            };
        }
        let incr = if cursed { -num } else { num };
        self.adjattrib(Attr::Str, incr, if givemsg { -1 } else { 1 })
            .1
    }

    /// C `losestr(num, knam, k_format)`: each point below the race minimum
    /// costs 3..6 HP and as much maximum HP instead, which can kill ("killed
    /// by terminal frailty" without a killer); the rest is lost silently.
    // C: attrib.c losestr
    pub fn losestr(&mut self, num: i32, killer: Killer) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let i = Attr::Str.index();
        let min = race_stats(self.hero_race).attr_min[i];
        if num <= 0 || self.progress.attr_base[i] < min {
            return events; // C impossible()
        }
        let (mut ustr, mut num, mut dmg) = (self.progress.attr_base[i] - num, num, 0);
        while ustr < min {
            ustr += 1;
            num -= 1;
            dmg += self.rn1(4, 3);
        }
        let waspolyd = self.hero.polymorph.is_some();
        if dmg > 0 {
            let killer = if killer.name.is_empty() {
                Killer::by("terminal frailty")
            } else {
                killer
            };
            if self.losehp(dmg, killer, &mut events) {
                return events;
            }
            self.lower_max_hp_after_losestr(dmg, waspolyd);
        }
        if num > 0 && (self.hero.polymorph.is_some() || !waspolyd) {
            self.adjattrib_into(Attr::Str, -num, 1, &mut events);
        }
        events
    }

    /// `losestr`'s `setuhpmax` step: the form's maximum when still
    /// polymorphed (at least 1), else the hero's (at least `minuhpmax(1)`)
    /// unless the damage ended the polymorph.
    // C: attrib.c losestr
    fn lower_max_hp_after_losestr(&mut self, dmg: i32, waspolyd: bool) {
        let Some(p) = self.arena.actors.get_mut(self.player_id) else {
            return;
        };
        if let Some(form) = self.hero.polymorph.as_mut() {
            form.max_hp = (form.max_hp - dmg).max(1);
            form.hp = form.hp.min(form.max_hp);
            (p.max_hp, p.hp) = (form.max_hp as u32, form.hp.max(0) as u32);
        } else if !waspolyd {
            let uhpmin = p.level.max(1);
            if p.max_hp > uhpmin {
                p.max_hp = p.max_hp.saturating_sub(dmg as u32).max(uhpmin);
                p.hp = p.hp.min(p.max_hp);
                let h = &mut self.hero;
                (h.base_hp, h.base_max_hp) = (p.hp as i32, p.max_hp as i32);
            }
        }
    }

    /// C `restore_attrib`: count down each temporary change (`ATIME`) and
    /// step `ATEMP` back toward its resting value (-1 for Str while Weak,
    /// else 0; wounded legs are not modelled). Not called each turn (C does
    /// not either).
    // C: attrib.c restore_attrib
    pub fn restore_attrib(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let mut changed = false;
        for i in 0..6 {
            let weak = i == Attr::Str.index() && self.hero_is_weak();
            let equilibrium = if weak { -1 } else { 0 };
            let p = &mut self.progress;
            if p.atemp[i] != equilibrium && p.atime[i] != 0 {
                p.atime[i] -= 1;
                if p.atime[i] == 0 {
                    p.atemp[i] += if p.atemp[i] > 0 { -1 } else { 1 };
                    changed = true;
                    if self.progress.atemp[i] != 0 {
                        self.progress.atime[i] = 100 / self.acurr(Attr::Con);
                    }
                }
            }
        }
        if changed {
            self.encumber_msg(&mut events);
        }
        events
    }

    /// C `u.uhs >= WEAK`.
    pub(crate) fn hero_is_weak(&self) -> bool {
        let hunger = hunger_of_nutrition(self.player_nutrition, self.acurr(Attr::Con));
        matches!(
            hunger,
            HungerState::Weak | HungerState::Fainting | HungerState::Starved
        )
    }

    /// The attribute potions of `dopotion`; false for any other potion.
    // C: potion.c peffects
    pub(crate) fn quaff_attribute_potion(
        &mut self,
        potion: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let kind = resolve_item_def(potion, &self.ruleset).and_then(|def| def.id);
        if kind == Some(ItemKindId::POT_GAIN_ABILITY) {
            self.peffect_gain_ability(potion.buc, events);
        } else if kind == Some(ItemKindId::POT_RESTORE_ABILITY) {
            self.peffect_restore_ability(potion.buc, events);
        } else if kind == Some(ItemKindId::POT_GAIN_LEVEL) {
            self.peffect_gain_level(potion.buc, events);
        } else {
            return false;
        }
        true
    }

    /// C `peffect_gain_ability`: cursed tastes foul; blessed raises every
    /// attribute; otherwise up to six random tries for one that can rise.
    /// Sustain ability ("nothing happens") is not modelled yet.
    // C: potion.c peffect_gain_ability
    fn peffect_gain_ability(&mut self, buc: Buc, events: &mut Vec<GameEvent>) {
        if buc == Buc::Cursed {
            say(events, Messages::gain_ability_cursed(self.locale));
            return;
        }
        let blessed = buc == Buc::Blessed;
        let mut i = 0;
        for ii in (1..=6).rev() {
            if !blessed {
                i = self.rn2(6) as usize;
            }
            let itmp = if blessed || ii == 1 { 0 } else { -1 };
            if self.adjattrib_into(Attr::ALL[i], 1, itmp, events) && !blessed {
                break;
            }
            i += usize::from(blessed);
        }
    }

    /// C `peffect_restore_ability`: from a random attribute, raise the first
    /// one below its maximum back to it (every one when blessed), clearing
    /// its abuse; then a lost level comes back (every one when blessed).
    // C: potion.c peffect_restore_ability
    fn peffect_restore_ability(&mut self, buc: Buc, events: &mut Vec<GameEvent>) {
        let (cursed, blessed) = (buc == Buc::Cursed, buc == Buc::Blessed);
        let trouble = blessed && self.unfixable_trouble();
        say(
            events,
            Messages::restore_ability(cursed, blessed, trouble, self.locale),
        );
        if cursed {
            return;
        }
        let mut i = self.rn2(6) as usize;
        for _ in 0..6 {
            let p = &mut self.progress;
            if p.attr_base[i] < p.attr_max[i] {
                p.attr_base[i] = p.attr_max[i];
                p.attr_exercise[i] = p.attr_exercise[i].max(0);
                if !blessed {
                    break;
                }
            }
            i = (i + 1) % 6;
        }
        while self.hero_level() < self.progress.level_max {
            self.pluslvl(false, events);
            if !blessed {
                break;
            }
        }
    }

    /// C `unfixable_trouble_count(FALSE) > 0` over what the sim models:
    /// stoning, sliming, stun, confusion, hallucination and hunger's Str
    /// loss (sickness, vomiting, deafness, strangling and legs are not).
    // C: apply.c unfixable_trouble_count
    fn unfixable_trouble(&self) -> bool {
        let a = &self.hero.afflictions;
        let t = &a.transient;
        a.petrification.is_some()
            || a.sliming.is_some()
            || t.stunned > 0
            || t.confused > 0
            || t.hallucinating > 0
            || (self.progress.atemp[Attr::Str.index()] < 0 && self.hero_is_weak())
    }
}
